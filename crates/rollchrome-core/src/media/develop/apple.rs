//! Apple's Core Image RAW engine (`CIRAWFilter`) for Rollchrome's neutral on macOS (AR-1).
//!
//! Renders RAW bytes directly into 16-bit ROMM-encoded ProPhoto RGB (`kCGColorSpaceROMMRGB`)
//! in sensor orientation, leaving `Developed.orientation` to carry the file's EXIF orientation
//! for downstream stages (`render_sized`, Edit) just as the `rawler` path does.

use std::ptr::NonNull;

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGColorSpaceExtendedLinearSRGB, kCGColorSpaceROMMRGB, kCGColorSpaceSRGB, CGColorSpace,
};
use objc2_core_image::{kCIFormatRGBA16, kCIFormatRGBA8, kCIFormatRGBAf, CIContext, CIRAWFilter};
use objc2_foundation::NSData;
use phototools_core::error::Error;

use super::{Demosaic, Developed, LinearProPhoto, Rendered};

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

/// Applies `AppleOptions` to an open `CIRAWFilter`.
///
/// # Safety
/// `filter` must be a valid `CIRAWFilter` instance.
unsafe fn apply_apple_options(filter: &CIRAWFilter, options: &AppleOptions) {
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

/// Runs `f` with a thread-local `CIContext`, avoiding Metal pipeline setup per call.
fn with_ci_context<R>(f: impl FnOnce(&CIContext) -> R) -> R {
    thread_local! {
        // SAFETY: `CIContext::new()` returns a valid Core Image context for this thread.
        static CI_CTX: objc2::rc::Retained<CIContext> = unsafe { CIContext::new() };
    }
    CI_CTX.with(|ctx| f(ctx))
}

/// Validates exposure and opens `raw` in `CIRAWFilter`.
fn open_raw_filter(
    raw: &[u8],
    exposure_ev: f32,
) -> Result<objc2::rc::Retained<CIRAWFilter>, Error> {
    if !exposure_ev.is_finite() || !(-4.0..=4.0).contains(&exposure_ev) {
        return Err(Error::Refused(format!(
            "exposure_ev {exposure_ev} is outside supported range -4.0..=4.0 or not finite"
        )));
    }
    let data = NSData::with_bytes(raw);
    // SAFETY: `data` is a valid `NSData` backed by `raw`; `None` hint asks Core Image to infer
    // the RAW format from the bytes, returning `None` if unsupported.
    unsafe { CIRAWFilter::filterWithImageData_identifierHint(&data, None) }
        .ok_or_else(|| Error::Refused("Core Image cannot open this RAW".to_string()))
}

/// Develops RAW bytes through Core Image's `CIRAWFilter` into 16-bit ROMM ProPhoto RGB
/// in sensor orientation.
pub fn develop_apple(raw: &[u8], options: &AppleOptions) -> Result<Developed, Error> {
    let filter = open_raw_filter(raw, options.exposure_ev)?;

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
        apply_apple_options(&filter, options);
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

    // SAFETY: `ctx` is a thread-local `CIContext`; `buf` is allocated with `w * h * 4` `u16`s
    // (`row_bytes = w * 8` bytes per row) matching `bounds` (`w x h`) and `kCIFormatRGBA16`.
    with_ci_context(|ctx| unsafe {
        ctx.render_toBitmap_rowBytes_bounds_format_colorSpace(
            &image,
            ptr,
            row_bytes,
            bounds,
            kCIFormatRGBA16,
            Some(&cs),
        );
    });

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

/// Renders an upright 8-bit sRGB JPEG (quality 90) preview directly from `CIRAWFilter` at
/// `max_edge` using `scaleFactor` (and `draftModeEnabled` when `draft` is true) so Core Image
/// decodes at preview resolution rather than full size (AR-2).
pub fn render_apple_preview(
    raw: &[u8],
    options: &AppleOptions,
    max_edge: u32,
    draft: bool,
) -> Result<Rendered, Error> {
    if max_edge == 0 {
        return Err(Error::Refused(
            "max_edge must be at least 1 pixel".to_string(),
        ));
    }
    let filter = open_raw_filter(raw, options.exposure_ev)?;

    // SAFETY: `filter` is a valid `CIRAWFilter`; we leave its orientation at the file's EXIF
    // orientation so `outputImage` is upright for display.
    // For draft previews we use `scaleFactor` + `draftModeEnabled` for sub-150ms speed; for full
    // previews we decode at full resolution so local tone mapping and sharpening match export
    // (<= 2/255) and downscale the 8-bit sRGB frame afterward.
    unsafe {
        if draft {
            let native = filter.nativeSize();
            let full_long = native.width.max(native.height);
            if full_long.is_finite() && full_long > max_edge as f64 {
                let scale = (max_edge as f64 / full_long).clamp(0.05, 1.0) as f32;
                filter.setScaleFactor(scale);
            }
            filter.setDraftModeEnabled(true);
        }
        apply_apple_options(&filter, options);
    }

    // SAFETY: `filter` is a valid `CIRAWFilter`; `outputImage()` returns `Option<Retained<CIImage>>`.
    let image = unsafe { filter.outputImage() }
        .ok_or_else(|| Error::Internal("Core Image produced no preview image".to_string()))?;

    // SAFETY: `image` is a valid `CIImage`.
    let extent = unsafe { image.extent() };
    let w = if extent.size.width.is_finite() && extent.size.width > 0.0 {
        extent.size.width as usize
    } else {
        return Err(Error::Internal(format!(
            "Core Image preview image has invalid width: {extent:?}"
        )));
    };
    let h = if extent.size.height.is_finite() && extent.size.height > 0.0 {
        extent.size.height as usize
    } else {
        return Err(Error::Internal(
            "Core Image preview image has invalid height".to_string(),
        ));
    };

    let cs = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or_else(|| Error::Internal("failed to create sRGB CGColorSpace".to_string()))?;

    let pixel_count = w
        .checked_mul(h)
        .ok_or_else(|| Error::Internal("Core Image preview dimensions overflow".to_string()))?;
    let rgba_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| Error::Internal("Core Image preview buffer size overflow".to_string()))?;
    let mut buf = vec![0u8; rgba_len];
    let row_bytes = isize::try_from(w * 4)
        .map_err(|_| Error::Internal("Core Image preview rowBytes overflow".to_string()))?;
    let ptr = NonNull::new(buf.as_mut_ptr().cast())
        .ok_or_else(|| Error::Internal("Core Image preview buffer pointer is null".to_string()))?;

    let bounds = CGRect::new(
        CGPoint::new(extent.origin.x, extent.origin.y),
        CGSize::new(w as f64, h as f64),
    );

    // SAFETY: `ctx` is a thread-local `CIContext`; `buf` is allocated with `w * h * 4` `u8`s
    // (`row_bytes = w * 4`) matching `bounds` (`w x h`) and `kCIFormatRGBA8`.
    with_ci_context(|ctx| unsafe {
        ctx.render_toBitmap_rowBytes_bounds_format_colorSpace(
            &image,
            ptr,
            row_bytes,
            bounds,
            kCIFormatRGBA8,
            Some(&cs),
        );
    });

    let mut rgb = Vec::with_capacity(pixel_count * 3);
    for px in buf.as_chunks::<4>().0 {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let (out_w, out_h, out_rgb) = if w.max(h) > max_edge as usize {
        let (nw, nh) = super::render::downscaled_size(w as u32, h as u32, max_edge);
        let src_img = fast_image_resize::images::Image::from_vec_u8(
            w as u32,
            h as u32,
            rgb,
            fast_image_resize::PixelType::U8x3,
        )
        .map_err(|e| Error::Internal(format!("preview resize source failed: {e}")))?;
        let mut dst_img =
            fast_image_resize::images::Image::new(nw, nh, fast_image_resize::PixelType::U8x3);
        let mut resizer = fast_image_resize::Resizer::new();
        let resize_opts = fast_image_resize::ResizeOptions::new().resize_alg(
            fast_image_resize::ResizeAlg::Convolution(fast_image_resize::FilterType::Lanczos3),
        );
        resizer
            .resize(&src_img, &mut dst_img, Some(&resize_opts))
            .map_err(|e| Error::Internal(format!("preview resize failed: {e}")))?;
        (nw, nh, dst_img.into_vec())
    } else {
        (w as u32, h as u32, rgb)
    };
    let rgb_buf = image::ImageBuffer::<image::Rgb<u8>, Vec<u8>>::from_raw(out_w, out_h, out_rgb)
        .ok_or_else(|| {
            Error::Internal("failed to construct 8-bit RGB buffer from Core Image".to_string())
        })?;
    let dyn_img = image::DynamicImage::ImageRgb8(rgb_buf);
    let opts = phototools_core::media::jpeg::JpegOptions::deliverable(90);
    let bytes = phototools_core::media::jpeg::encode(&dyn_img, &opts)?;

    Ok(Rendered {
        bytes,
        width: out_w,
        height: out_h,
        extension: "jpg",
    })
}

/// Develops RAW bytes through Core Image's `CIRAWFilter` into scene-referred linear ProPhoto RGB
/// in sensor orientation, with Apple's tone curve disabled (`boostAmount = 0`, `boostShadowAmount = 0`).
///
/// Values above `1.0` are kept because the looks expect scene-referred input (AR-3).
pub fn develop_apple_linear(raw: &[u8], options: &AppleOptions) -> Result<LinearProPhoto, Error> {
    let filter = open_raw_filter(raw, options.exposure_ev)?;

    // SAFETY: `filter` is a valid `CIRAWFilter` instance; `CGImagePropertyOrientation` is `#[repr(u32)]`.
    let raw_orientation = unsafe { filter.orientation() } as u16;
    let orientation = if (1..=8).contains(&raw_orientation) {
        raw_orientation
    } else {
        1
    };

    // SAFETY: `filter` is a valid `CIRAWFilter`. Resetting orientation to 1 (Up) keeps pixels in
    // sensor orientation; setting `boostAmount` (and `boostShadowAmount` when supported) to 0.0
    // keeps the output scene-referred linear without Apple's tone curve.
    unsafe {
        let _: () = objc2::msg_send![&*filter, setOrientation: 1u32];
        filter.setBoostAmount(0.0);
        let has_shadow_boost: bool = objc2::msg_send![
            &*filter,
            respondsToSelector: objc2::sel!(setBoostShadowAmount:)
        ];
        if has_shadow_boost {
            filter.setBoostShadowAmount(0.0);
        }
        apply_apple_options(&filter, options);
    }

    // SAFETY: `filter` is a valid `CIRAWFilter`; `outputImage()` returns `Option<Retained<CIImage>>`.
    let image = unsafe { filter.outputImage() }
        .ok_or_else(|| Error::Internal("Core Image produced no linear output image".to_string()))?;

    // SAFETY: `image` is a valid `CIImage`.
    let extent = unsafe { image.extent() };
    let w = if extent.size.width.is_finite() && extent.size.width > 0.0 {
        extent.size.width as usize
    } else {
        return Err(Error::Internal(format!(
            "Core Image linear output image has invalid width: {extent:?}"
        )));
    };
    let h = if extent.size.height.is_finite() && extent.size.height > 0.0 {
        extent.size.height as usize
    } else {
        return Err(Error::Internal(
            "Core Image linear output image has invalid height".to_string(),
        ));
    };

    // Render into extended linear sRGB so out-of-sRGB-gamut values and scene highlights > 1.0 are
    // preserved before converting to linear ProPhoto RGB.
    let cs = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceExtendedLinearSRGB })).ok_or_else(
        || Error::Internal("failed to create ExtendedLinearSRGB CGColorSpace".to_string()),
    )?;

    let pixel_count = w.checked_mul(h).ok_or_else(|| {
        Error::Internal("Core Image linear output dimensions overflow".to_string())
    })?;
    let rgba_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| Error::Internal("Core Image linear buffer size overflow".to_string()))?;
    let mut buf = vec![0f32; rgba_len];
    let row_bytes = isize::try_from(w * 16)
        .map_err(|_| Error::Internal("Core Image linear rowBytes overflow".to_string()))?;
    let ptr = NonNull::new(buf.as_mut_ptr().cast())
        .ok_or_else(|| Error::Internal("Core Image linear buffer pointer is null".to_string()))?;

    let bounds = CGRect::new(
        CGPoint::new(extent.origin.x, extent.origin.y),
        CGSize::new(w as f64, h as f64),
    );

    // SAFETY: `ctx` is a thread-local `CIContext`; `buf` is allocated with `w * h * 4` `f32`s
    // (`row_bytes = w * 16`) matching `bounds` (`w x h`) and `kCIFormatRGBAf`.
    with_ci_context(|ctx| unsafe {
        ctx.render_toBitmap_rowBytes_bounds_format_colorSpace(
            &image,
            ptr,
            row_bytes,
            bounds,
            kCIFormatRGBAf,
            Some(&cs),
        );
    });

    let m = super::colour::srgb_to_prophoto_matrix();
    let mut pixels = Vec::with_capacity(pixel_count);
    for px in buf.as_chunks::<4>().0 {
        let p = super::colour::mul_3x3_vec(m, [px[0], px[1], px[2]]);
        pixels.push([p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)]);
    }

    Ok(LinearProPhoto {
        width: w as u32,
        height: h as u32,
        pixels,
        orientation,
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

    #[test]
    fn an_apple_preview_fits_the_long_edge_it_was_given() {
        let raw = make_test_dng(400, 300, None, 4000);
        let rendered = render_apple_preview(&raw, &AppleOptions::default(), 200, false)
            .expect("render apple preview");
        assert_eq!(rendered.extension, "jpg");
        assert_eq!(rendered.width.max(rendered.height), 200);
        assert!(rendered.width > rendered.height);
    }

    #[test]
    fn an_apple_preview_is_upright() {
        let raw = make_test_dng(400, 300, Some(6), 4000);
        let rendered = render_apple_preview(&raw, &AppleOptions::default(), 200, false)
            .expect("render oriented apple preview");
        // Orientation 6 (90 deg CW) swaps 400x300 sensor into 150x200 upright display.
        assert!(
            rendered.height > rendered.width,
            "expected upright portrait, got {}x{}",
            rendered.width,
            rendered.height
        );
        assert_eq!(rendered.height, 200);
    }

    #[test]
    fn apple_s_linear_picture_has_the_file_s_size() {
        let raw = make_test_dng(256, 192, Some(6), 4000);
        let linear = develop_apple_linear(&raw, &AppleOptions::default())
            .expect("develop linear apple image");
        assert_eq!(linear.width, 256);
        assert_eq!(linear.height, 192);
        assert_eq!(linear.orientation, 6);
        assert_eq!(linear.pixels.len(), 256 * 192);
    }

    #[test]
    fn apple_s_linear_picture_is_scene_referred() {
        let raw = make_test_dng(256, 192, None, 2000);
        let base = develop_apple_linear(&raw, &AppleOptions::default()).expect("base linear");
        let plus_one_ev = develop_apple_linear(
            &raw,
            &AppleOptions {
                exposure_ev: 1.0,
                ..AppleOptions::default()
            },
        )
        .expect("+1 EV linear");

        let mean_rgb = |p: &LinearProPhoto| -> f64 {
            let sum: f64 = p
                .pixels
                .iter()
                .map(|px| f64::from(px[0]) + f64::from(px[1]) + f64::from(px[2]))
                .sum();
            sum / (p.pixels.len() * 3) as f64
        };
        let b = mean_rgb(&base);
        let e = mean_rgb(&plus_one_ev);
        assert!(b > 0.0, "base linear mean must be positive, got {b}");
        let ratio = e / b;
        assert!(
            (1.8..=2.2).contains(&ratio),
            "expected +1 EV to double linear values within 10% (1.8..=2.2), got {ratio:.4} ({b:.6} -> {e:.6})"
        );
    }
}
