//! Apple's Core Image RAW engine (`CIRAWFilter`) for Rollchrome's neutral on macOS (AR-1).
//!
//! Renders RAW bytes directly into 16-bit ROMM-encoded ProPhoto RGB (`kCGColorSpaceROMMRGB`)
//! in sensor orientation, leaving `Developed.orientation` to carry the file's EXIF orientation
//! for downstream stages (`render_sized`, Edit) just as the `rawler` path does.

use std::ptr::NonNull;

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{kCGColorSpaceROMMRGB, CGColorSpace};
use objc2_core_image::{kCIFormatRGBA16, CIContext, CIRAWFilter};
use objc2_foundation::NSData;
use phototools_core::error::Error;

use super::{Demosaic, Developed};

/// Options passed to Apple's Core Image RAW engine (`CIRAWFilter`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppleOptions {
    /// Exposure adjustment in stops added to Apple's own exposure (`0.0` = Apple's default).
    pub exposure_ev: f32,
    /// Whether to enable Apple's built-in lens correction when supported by the file.
    pub lens_correction: bool,
    /// Optional luminance noise reduction (`None` keeps Apple's default for the file).
    pub luminance_noise_reduction: Option<f32>,
    /// Optional capture sharpness (`None` keeps Apple's default for the file).
    pub sharpness: Option<f32>,
}

impl Default for AppleOptions {
    fn default() -> Self {
        Self {
            exposure_ev: 0.0,
            lens_correction: true,
            luminance_noise_reduction: None,
            sharpness: None,
        }
    }
}

/// Apple's own default slider values read from a fresh `CIRAWFilter` for a file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppleDefaults {
    pub luminance_noise_reduction: f32,
    pub sharpness: f32,
}

/// Reads Apple's default luminance noise reduction and sharpness for `raw` before any options
/// are modified. Returns `None` if Core Image cannot open the bytes.
pub fn apple_defaults(raw: &[u8]) -> Option<AppleDefaults> {
    let data = NSData::with_bytes(raw);
    // SAFETY: `data` is a valid `NSData` backed by `raw`; `filterWithImageData_identifierHint`
    // accepts a `nil` hint and returns `None` when Core Image cannot decode the bytes.
    let filter = unsafe { CIRAWFilter::filterWithImageData_identifierHint(&data, None) }?;
    // SAFETY: `filter` is a valid `CIRAWFilter` instance; both getters return scalar `f32` values.
    let (luminance_noise_reduction, sharpness) = unsafe {
        (
            filter.luminanceNoiseReductionAmount(),
            filter.sharpnessAmount(),
        )
    };
    Some(AppleDefaults {
        luminance_noise_reduction,
        sharpness,
    })
}

/// Develops RAW bytes through Core Image's `CIRAWFilter` into 16-bit ROMM ProPhoto RGB
/// in sensor orientation.
pub fn develop_apple(raw: &[u8], options: &AppleOptions) -> Result<Developed, Error> {
    if !options.exposure_ev.is_finite() || !(-4.0..=4.0).contains(&options.exposure_ev) {
        return Err(Error::Refused(format!(
            "exposure_ev {} is outside supported range -4.0..=4.0 or not finite",
            options.exposure_ev
        )));
    }

    let data = NSData::with_bytes(raw);
    // SAFETY: `data` is a valid `NSData` backed by `raw`; `None` hint asks Core Image to infer
    // the RAW format from the bytes, returning `None` if unsupported.
    let filter = unsafe { CIRAWFilter::filterWithImageData_identifierHint(&data, None) }
        .ok_or_else(|| Error::Refused("Core Image cannot open this RAW".to_string()))?;

    // Read the file's EXIF orientation before resetting the filter to sensor orientation (1),
    // so downstream `render_sized` and Edit treat `Developed` identically to the rawler path.
    // SAFETY: `filter` is a valid `CIRAWFilter` instance; `CGImagePropertyOrientation` is `#[repr(u32)]`.
    let raw_orientation = unsafe { filter.orientation() } as u16;
    let orientation = if (1..=8).contains(&raw_orientation) {
        raw_orientation
    } else {
        1
    };

    // SAFETY: `filter` is a valid `CIRAWFilter`; `CGImagePropertyOrientation` has `u32::ENCODING`,
    // and setting orientation to 1 (Up) disables rotation in `outputImage` so pixels stay in
    // sensor orientation.
    unsafe {
        let _: () = objc2::msg_send![&*filter, setOrientation: 1u32];

        if options.exposure_ev != 0.0 {
            let base_exposure = filter.exposure();
            filter.setExposure(base_exposure + options.exposure_ev);
        }
        if filter.isLensCorrectionSupported() {
            filter.setLensCorrectionEnabled(options.lens_correction);
        }
        if let Some(nr) = options.luminance_noise_reduction {
            filter.setLuminanceNoiseReductionAmount(nr);
        }
        if let Some(sharpness) = options.sharpness {
            filter.setSharpnessAmount(sharpness);
        }
    }

    // SAFETY: `filter` is a valid `CIRAWFilter`; `outputImage()` returns `Option<Retained<CIImage>>`.
    let image = unsafe { filter.outputImage() }
        .ok_or_else(|| Error::Internal("Core Image produced no output image".to_string()))?;

    // SAFETY: `image` is a valid `CIImage`.
    let extent = unsafe { image.extent() };
    let w = if extent.size.width.is_finite() && extent.size.width > 0.0 {
        extent.size.width as usize
    } else {
        return Err(Error::Internal(format!(
            "Core Image output image has invalid width: {extent:?}"
        )));
    };
    let h = if extent.size.height.is_finite() && extent.size.height > 0.0 {
        extent.size.height as usize
    } else {
        return Err(Error::Internal(
            "Core Image output image has invalid height".to_string(),
        ));
    };

    let cs = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceROMMRGB }))
        .ok_or_else(|| Error::Internal("failed to create ROMMRGB CGColorSpace".to_string()))?;

    let pixel_count = w
        .checked_mul(h)
        .ok_or_else(|| Error::Internal("Core Image output dimensions overflow".to_string()))?;
    let rgba_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| Error::Internal("Core Image RGBA buffer size overflow".to_string()))?;
    let mut buf = vec![0u16; rgba_len];
    let row_bytes = isize::try_from(w * 8)
        .map_err(|_| Error::Internal("Core Image rowBytes overflow".to_string()))?;
    let ptr = NonNull::new(buf.as_mut_ptr().cast())
        .ok_or_else(|| Error::Internal("Core Image output buffer pointer is null".to_string()))?;

    let bounds = CGRect::new(
        CGPoint::new(extent.origin.x, extent.origin.y),
        CGSize::new(w as f64, h as f64),
    );

    // SAFETY: `ctx` is a thread-local `CIContext` (reused across calls on the same thread to avoid
    // rebuilding the Metal pipeline per photograph); `buf` is allocated with `w * h * 4` `u16`s
    // (`row_bytes = w * 8` bytes per row) matching `bounds` (`w x h`) and `kCIFormatRGBA16`.
    unsafe {
        thread_local! {
            static CI_CTX: objc2::rc::Retained<CIContext> = unsafe { CIContext::new() };
        }
        CI_CTX.with(|ctx| {
            ctx.render_toBitmap_rowBytes_bounds_format_colorSpace(
                &image,
                ptr,
                row_bytes,
                bounds,
                kCIFormatRGBA16,
                Some(&cs),
            );
        });
    }

    let mut rgb = Vec::with_capacity(pixel_count * 3);
    for px in buf.as_chunks::<4>().0 {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let image = image::ImageBuffer::<image::Rgb<u16>, Vec<u16>>::from_raw(w as u32, h as u32, rgb)
        .ok_or_else(|| {
            Error::Internal("failed to construct 16-bit RGB buffer from Core Image".to_string())
        })?;

    Ok(Developed {
        image,
        orientation,
        // Nothing downstream of `Developed` reads `demosaic` (verified via grep across crates/).
        demosaic: Demosaic::Bayer,
    })
}

#[cfg(test)]
#[allow(dead_code, clippy::duplicate_mod)]
#[path = "../../../tests/support/dng.rs"]
mod dng;

#[cfg(test)]
mod tests {
    use super::dng::DngBuilder;
    use super::*;

    fn make_test_dng(width: u32, height: u32, orientation: Option<u16>, value: u16) -> Vec<u8> {
        let mut builder = DngBuilder::new_bayer(width, height);
        builder.photometric = 34892; // LinearRaw — accepted by Apple's RawCamera without camera-specific tables
        builder.samples_per_pixel = 3;
        builder.orientation = orientation;
        let pixels = vec![value; (width * height * 3) as usize];
        builder.build(&pixels)
    }

    #[test]
    fn a_dng_develops_through_apple_s_engine_to_its_full_size() {
        let raw = make_test_dng(256, 192, None, 4000);
        std::fs::write("/tmp/test_synth.dng", &raw).unwrap();
        let dev = develop_apple(&raw, &AppleOptions::default()).expect("develop DNG");
        assert_eq!(dev.image.dimensions(), (256, 192));
    }

    #[test]
    fn the_file_s_orientation_is_carried_not_applied() {
        let raw = make_test_dng(256, 192, Some(6), 4000);
        let dev = develop_apple(&raw, &AppleOptions::default()).expect("develop oriented DNG");
        assert_eq!(dev.orientation, 6);
        assert_eq!(dev.image.dimensions(), (256, 192));
    }

    #[test]
    fn more_exposure_gives_a_brighter_picture() {
        let raw = make_test_dng(256, 192, None, 4000);
        let base = develop_apple(&raw, &AppleOptions::default()).expect("base exposure");
        let brighter = develop_apple(
            &raw,
            &AppleOptions {
                exposure_ev: 1.5,
                ..AppleOptions::default()
            },
        )
        .expect("brighter exposure");
        let mean = |img: &image::ImageBuffer<image::Rgb<u16>, Vec<u16>>| -> f64 {
            let sum: u64 = img.as_raw().iter().map(|&v| u64::from(v)).sum();
            sum as f64 / img.as_raw().len() as f64
        };
        assert!(
            mean(&brighter.image) > mean(&base.image),
            "expected +1.5 EV ({:.1}) > 0 EV ({:.1})",
            mean(&brighter.image),
            mean(&base.image)
        );
    }

    #[test]
    fn bytes_core_image_cannot_read_are_an_error_not_a_panic() {
        let res = develop_apple(b"not a raw image at all", &AppleOptions::default());
        assert!(res.is_err());
    }
}
