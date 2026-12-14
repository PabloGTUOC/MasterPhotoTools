//! Neutral RAW development pipeline (DV-1).
//!
//! Converts sensor RAW data into scene-referred linear ProPhoto RGB and 16-bit
//! ROMM-encoded ProPhoto RGB. Never uses or falls back to camera embedded previews;
//! all development is computed directly from sensor CFA data.
//!
//! Sensor CFA types supported:
//! - Bayer (2x2 RGB patterns) via rawler's PPG algorithm.
//! - Fujifilm X-Trans (6x6 RGB patterns) via our own cleanroom implementation.

use phototools_core::error::Error;
use rawler::cfa::PlaneColor;
use rawler::decoders::RawDecodeParams;
use rawler::imgop::sensor::bayer::ppg::PPGDemosaic;
use rawler::imgop::sensor::bayer::Demosaic as BayerDemosaic;
use rawler::imgop::xyz::Illuminant;
use rawler::imgop::Dim2;
use rawler::imgop::Point;
use rawler::imgop::Rect;
use rawler::pixarray::PixF32;
use rawler::rawimage::RawPhotometricInterpretation;
use rawler::rawsource::RawSource;
use rayon::prelude::*;

#[cfg(all(feature = "apple-raw", target_os = "macos"))]
pub mod apple;
pub mod colour;
pub mod corrections;
pub mod frame;
pub mod neutral;
pub mod noise;
pub mod panasonic;
pub mod preview;
pub mod preview_frame;
pub mod render;
pub mod sharpen;
pub mod shot;
pub mod tone;
pub mod xtrans;

pub use frame::{
    apply_camera_geometry, camera_distortion, camera_frame, crop_to_frame, undistort,
    CameraDistortion, FrameRect,
};
pub use neutral::{apply_neutral, calibration_for, NeutralCalibration};
pub use noise::{effective_noise_reduction, noise_level, NOISE_REFERENCE};
pub use preview::{DevelopPreview, PREVIEW_DRAFT_EDGE, PREVIEW_MAX_EDGE};
pub use preview_frame::{encode_develop_frame, DEVELOP_FRAME_HEADER_LEN, DEVELOP_FRAME_MAGIC};
pub use render::{
    downscaled_size, prophoto_icc_profile, render, render_sized, Look, LookSpace, OutputFormat,
    Rendered,
};
pub use sharpen::{output_sharpen, OUTPUT_SHARPEN};
pub use shot::{shot_info, ShotInfo};

/// Options controlling RAW development.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DevelopOptions {
    /// Exposure adjustment in stops (-4.0..=4.0 EV). Default: 0.0.
    pub exposure_ev: f32,
}

impl Default for DevelopOptions {
    fn default() -> Self {
        Self { exposure_ev: 0.0 }
    }
}

/// The demosaicing method selected based on sensor CFA layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demosaic {
    Bayer,
    XTrans,
}

/// Linear, scene-referred ProPhoto RGB stage.
#[derive(Debug, Clone)]
pub struct LinearProPhoto {
    pub width: u32,
    pub height: u32,
    /// Row-major RGB pixels in ProPhoto RGB primaries.
    pub pixels: Vec<[f32; 3]>,
    /// EXIF orientation 1–8 as reported by the raw decoder.
    pub orientation: u16,
    pub demosaic: Demosaic,
}

/// Corrects a linear development for its lens, from the lensfun database (DV-9).
///
/// Runs on the linear image in sensor orientation, which is what the lens models assume, and before
/// noise reduction and the look. `Err` carries why nothing was corrected — no profile, or no focal
/// length — and leaves the pixels as they were: an uncorrected photograph, not a failed one.
pub fn correct_lens(
    linear: &mut LinearProPhoto,
    raw: &[u8],
) -> Result<crate::media::lens::Applied, String> {
    let info = crate::media::lens::lens_info(raw)
        .ok_or_else(|| "the file's camera could not be read".to_string())?;
    let mut profile = crate::media::lens::profile_for(&info, linear.width, linear.height)?;
    if frame::camera_distortion(raw).is_some() || panasonic::panasonic_distortion(raw).is_some() {
        profile.correction.distortion = None;
    }
    let (pixels, applied) =
        crate::media::lens::correct(linear.width, linear.height, &linear.pixels, &profile);
    linear.pixels = pixels;
    Ok(applied)
}

/// Developed 16-bit ProPhoto RGB image.
pub struct Developed {
    /// 16-bit ProPhoto RGB image buffer with ROMM transfer function applied.
    pub image: image::ImageBuffer<image::Rgb<u16>, Vec<u16>>,
    pub orientation: u16,
    pub demosaic: Demosaic,
}

/// Develops raw file bytes to scene-referred linear ProPhoto RGB.
///
/// Order of operations:
/// 1. Decode bytes with rawler inside catch_unwind (never panics out).
/// 2. Validate layout (CFA cpp == 1, Bayer or X-Trans). Rejects previews.
/// 3. Rescale black and white levels to 0.0..1.0 float.
/// 4. Demosaic active sensor area.
/// 5. As-shot white balance with highlight clamp to preserve neutral clipped highlights.
/// 6. Camera matrix to linear ProPhoto RGB with negative clamping.
/// 7. Default crop.
/// 8. Exposure scale multiplication.
pub fn develop_linear(raw: &[u8], options: &DevelopOptions) -> Result<LinearProPhoto, Error> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        develop_linear_impl(raw, options)
    }))
    .unwrap_or_else(|panic_payload| {
        let msg = if let Some(s) = panic_payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = panic_payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        Err(Error::Internal(format!("RAW development panicked: {msg}")))
    })
}

fn develop_linear_impl(raw: &[u8], options: &DevelopOptions) -> Result<LinearProPhoto, Error> {
    if !options.exposure_ev.is_finite() || options.exposure_ev < -4.0 || options.exposure_ev > 4.0 {
        return Err(Error::Refused(format!(
            "exposure_ev {} is outside supported range -4.0..=4.0 or not finite",
            options.exposure_ev
        )));
    }

    // Step 1: Decode inside catch_unwind
    let decode_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let source = RawSource::new_from_slice(raw);
        rawler::decode(&source, &RawDecodeParams::default())
    }));

    let mut raw_image = match decode_result {
        Ok(Ok(img)) => img,
        Ok(Err(e)) => return Err(Error::Refused(format!("RAW decode failed: {}", e))),
        Err(panic_payload) => {
            let msg = if let Some(s) = panic_payload.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = panic_payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic in rawler".to_string()
            };
            return Err(Error::Internal(format!("RAW decode panicked: {}", msg)));
        }
    };

    // Step 2: Validate CFA and samples per pixel (never use embedded preview)
    let cfa_config = match &raw_image.photometric {
        RawPhotometricInterpretation::LinearRaw => {
            return Err(Error::Refused(
                "unsupported RAW layout: linear DNG".to_string(),
            ));
        }
        RawPhotometricInterpretation::BlackIsZero => {
            return Err(Error::Refused(
                "unsupported RAW layout: monochrome".to_string(),
            ));
        }
        RawPhotometricInterpretation::Cfa(cfg) => cfg,
    };

    if raw_image.cpp != 1 {
        return Err(Error::Refused(format!(
            "unsupported RAW layout: {} samples per pixel (expected 1)",
            raw_image.cpp
        )));
    }

    let c = &cfa_config.cfa;
    let (cfa, demosaic) = {
        if !c.is_rgb() {
            if c.unique_colors() == 4 {
                return Err(Error::Refused(
                    "unsupported RAW layout: four-colour".to_string(),
                ));
            } else {
                return Err(Error::Refused(format!(
                    "unsupported RAW layout: non-RGB CFA pattern '{}'",
                    c
                )));
            }
        }
        if c.width == 2 && c.height == 2 {
            (c.clone(), Demosaic::Bayer)
        } else if c.width == 6 && c.height == 6 {
            (c.clone(), Demosaic::XTrans)
        } else {
            return Err(Error::Refused(format!(
                "unsupported RAW layout: CFA pattern size {}x{}",
                c.width, c.height
            )));
        }
    };

    // Validate crop area against sensor bounds
    if let Some(crop) = raw_image.crop_area {
        let crop_right = crop.p.x.saturating_add(crop.d.w);
        let crop_bottom = crop.p.y.saturating_add(crop.d.h);
        if crop_right > raw_image.width || crop_bottom > raw_image.height {
            return Err(Error::Refused(format!(
                "crop {}x{} at ({}, {}) extends beyond sensor size {}x{}",
                crop.d.w, crop.d.h, crop.p.x, crop.p.y, raw_image.width, raw_image.height
            )));
        }
    }

    // A Panasonic RW2 states its black 15 units low (DV-16), so the file's levels are replaced,
    // placed by the sensor's own CFA rather than rawler's fixed red, green, green, blue.
    if let (Some(rgb), Demosaic::Bayer) = (panasonic::rw2_black_levels(raw), demosaic) {
        let levels = panasonic::black_by_cfa_position(rgb, &cfa);
        raw_image.blacklevel = rawler::rawimage::BlackLevel::new(&levels, 2, 2, 1);
    }

    // Step 3: Rescale sensor levels to 0.0..1.0
    raw_image
        .apply_scaling()
        .map_err(|e| Error::Refused(format!("RAW sensor scaling failed: {}", e)))?;

    // Step 4: Demosaic active area or bounding box of active area and crop
    let full_rect = Rect::new(
        Point::new(0, 0),
        Dim2::new(raw_image.width, raw_image.height),
    );
    let active_area = raw_image.active_area.unwrap_or(full_rect);

    // rawler's camera tables can understate the active area (the X-Pro2's says
    // 5920 wide; the picture is 6016, and the file's crop is 6000 wide). The file's
    // own crop is the authority on what the camera meant to keep.
    // When the default crop is not inside the active area, demosaic the smallest
    // rectangle that contains both, clamped to 0..width x 0..height.
    let demosaic_rect = match raw_image.crop_area {
        Some(crop) => {
            let crop_inside = crop.p.x >= active_area.p.x
                && crop.p.y >= active_area.p.y
                && crop.p.x + crop.d.w <= active_area.p.x + active_area.d.w
                && crop.p.y + crop.d.h <= active_area.p.y + active_area.d.h;
            if crop_inside {
                active_area
            } else {
                let min_x = active_area.p.x.min(crop.p.x);
                let min_y = active_area.p.y.min(crop.p.y);
                let max_x = (active_area.p.x + active_area.d.w)
                    .max(crop.p.x + crop.d.w)
                    .min(raw_image.width);
                let max_y = (active_area.p.y + active_area.d.h)
                    .max(crop.p.y + crop.d.h)
                    .min(raw_image.height);
                Rect::new(
                    Point::new(min_x, min_y),
                    Dim2::new(max_x.saturating_sub(min_x), max_y.saturating_sub(min_y)),
                )
            }
        }
        None => active_area,
    };

    let pix_f32 = PixF32::new_with(
        raw_image.data.as_f32().into_owned(),
        raw_image.width,
        raw_image.height,
    );

    let demosaiced_rgb: Vec<[f32; 3]> = match demosaic {
        Demosaic::Bayer => {
            let ppg = PPGDemosaic::new();
            let c2d = ppg.demosaic(&pix_f32, &cfa, &PlaneColor::default(), demosaic_rect);
            c2d.into_inner()
        }
        Demosaic::XTrans => xtrans::demosaic(&pix_f32, &cfa, demosaic_rect),
    };

    // Step 5: As-shot white balance
    let wb = raw_image.wb_coeffs;
    if wb[0].is_nan()
        || wb[1].is_nan()
        || wb[2].is_nan()
        || wb[0] <= 0.0
        || wb[1] <= 0.0
        || wb[2] <= 0.0
    {
        return Err(Error::Refused("no white balance recorded".to_string()));
    }
    let min_wb = wb[0].min(wb[1]).min(wb[2]);
    let wb_norm = [wb[0] / min_wb, wb[1] / min_wb, wb[2] / min_wb];

    // Step 6: Camera matrix to linear ProPhoto
    let found_matrix = raw_image
        .color_matrix
        .get(&Illuminant::D65)
        .or_else(|| raw_image.color_matrix.values().next());

    let flat_mat = match found_matrix {
        Some(m) if m.len() >= 9 => m,
        _ => return Err(Error::Refused("no camera colour matrix found".to_string())),
    };
    let xyz2cam = [
        [flat_mat[0], flat_mat[1], flat_mat[2]],
        [flat_mat[3], flat_mat[4], flat_mat[5]],
        [flat_mat[6], flat_mat[7], flat_mat[8]],
    ];
    let cam2prophoto = colour::camera_to_prophoto(xyz2cam)?;

    // Transform pixels to ProPhoto in parallel
    // Clamping to at most 1.0 after white-balance keeps clipped highlights neutral:
    // a pixel clipped on sensor is 1.0 in each channel; after clamp it stays (1, 1, 1).
    let prophoto_pixels: Vec<[f32; 3]> = demosaiced_rgb
        .into_par_iter()
        .map(|p| {
            let wb_clamped = [
                (p[0] * wb_norm[0]).min(1.0),
                (p[1] * wb_norm[1]).min(1.0),
                (p[2] * wb_norm[2]).min(1.0),
            ];
            let pro = colour::mul_3x3_vec(cam2prophoto, wb_clamped);
            [pro[0].max(0.0), pro[1].max(0.0), pro[2].max(0.0)]
        })
        .collect();

    // Step 7: Default crop
    let dw = demosaic_rect.width();
    let dh = demosaic_rect.height();

    let (mut final_pixels, final_w, final_h) = if let Some(crop) = raw_image.crop_area {
        let cw = crop.width();
        let ch = crop.height();
        let off_x = crop.p.x.saturating_sub(demosaic_rect.p.x);
        let off_y = crop.p.y.saturating_sub(demosaic_rect.p.y);

        let cropped: Vec<[f32; 3]> = (0..ch)
            .into_par_iter()
            .flat_map(|cy| {
                let sy = off_y + cy;
                let row_start = sy * dw;
                let mut row = Vec::with_capacity(cw);
                for cx in 0..cw {
                    let sx = off_x + cx;
                    row.push(prophoto_pixels[row_start + sx]);
                }
                row
            })
            .collect();
        (cropped, cw as u32, ch as u32)
    } else {
        (prophoto_pixels, dw as u32, dh as u32)
    };

    // Step 8: Exposure adjustment
    let exp_scale = 2.0f32.powf(options.exposure_ev);
    if (exp_scale - 1.0).abs() > 1e-6 {
        final_pixels.par_iter_mut().for_each(|p| {
            p[0] *= exp_scale;
            p[1] *= exp_scale;
            p[2] *= exp_scale;
        });
    }

    let orientation = if let Some(v) = panasonic::rw2_orientation(raw) {
        v
    } else {
        let ori = raw_image.orientation.to_u16();
        if ori == 0 {
            1
        } else {
            ori
        }
    };

    Ok(LinearProPhoto {
        width: final_w,
        height: final_h,
        pixels: final_pixels,
        orientation,
        demosaic,
    })
}

/// Reduces sensor noise on scene-referred linear ProPhoto RGB before look application.
///
/// Sensor noise must be removed on the linear RAW before the look is applied because looks
/// (film simulations, built-in camera looks, and LUTs) set their own exposure, lift dark
/// tones, and apply contrast or edge effects that amplify speckle. In addition, film simulations
/// apply physical grain which must not be smoothed away.
/// At `amount == 0.0`, returns pixels unchanged without performing filtering.
pub fn reduce_noise(
    width: u32,
    height: u32,
    pixels: &[[f32; 3]],
    amount: f32,
    scale: f32,
) -> Vec<[f32; 3]> {
    if amount == 0.0 || pixels.is_empty() {
        return pixels.to_vec();
    }

    // Measured on PB081584 at 100%: noise reduction 25 with luminance 25 leaves face detail
    // 0.92 against the camera's 1.43 and erases texture. Colour noise reduction at 25 removes
    // blotches (chroma noise 4.60 -> 0.27); at luminance 10 (amount * 0.4), noise is 2.08
    // (the camera's level) and face detail is 2.20 (DV-12).
    let detail = crate::media::edit::detail::Detail {
        noise_luminance: amount * 0.4,
        noise_colour: amount,
        ..Default::default()
    };

    let mut data = Vec::with_capacity(pixels.len() * 3);
    for p in pixels {
        data.push(p[0]);
        data.push(p[1]);
        data.push(p[2]);
    }

    let src = crate::media::edit::pipeline::LinearBuffer {
        width,
        height,
        data,
    };

    let out = crate::media::edit::detail::apply_detail(&src, &detail, scale);

    let mut out_pixels = Vec::with_capacity((width * height) as usize);
    for chunk in out.data.as_chunks::<3>().0 {
        out_pixels.push([chunk[0], chunk[1], chunk[2]]);
    }
    out_pixels
}

/// Converts linear ProPhoto RGB pixels to a developed 16-bit ProPhoto RGB image
/// using the base tone curve and ROMM encoding.
/// Maps every pixel to three output values in parallel, into one buffer allocated up front (DV-8).
///
/// `par_iter().flat_map(|p| [a, b, c]).collect()` builds its result out of many small vectors that
/// are then joined: on a 10 MP frame that cost about a second per pass and gigabytes of transient
/// memory, more than demosaicing. The closures are unchanged, so the output is the same, byte for byte.
pub(crate) fn par_map_rgb<I, O, F>(input: &[I], f: F) -> Vec<O>
where
    I: Sync,
    O: Copy + Default + Send + Sync,
    F: Fn(&I) -> [O; 3] + Sync + Send,
{
    let mut out = vec![O::default(); input.len() * 3];
    out.par_chunks_exact_mut(3)
        .zip(input.par_iter())
        .with_min_len(4096)
        .for_each(|(o, i)| o.copy_from_slice(&f(i)));
    out
}

/// The tone curve applied when converting linear ProPhoto RGB to developed image (DV-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneCurve {
    /// The base tone curve (gentle lift + quadratic shoulder), under the built-in and custom LUT looks.
    Base,
    /// The camera-standard S-curve, for a photograph with no look.
    Standard,
}

pub fn linear_to_developed_with(
    width: u32,
    height: u32,
    pixels: &[[f32; 3]],
    orientation: u16,
    demosaic: Demosaic,
    tone: ToneCurve,
) -> Result<Developed, Error> {
    let u16_data: Vec<u16> = par_map_rgb(pixels, |p| {
        let mut out = [0u16; 3];
        for c in 0..3 {
            let t = match tone {
                ToneCurve::Base => tone::base_tone(p[c]),
                ToneCurve::Standard => tone::standard_tone(p[c]),
            };
            let enc = tone::prophoto_encode(t);
            out[c] = (enc * 65535.0).round().clamp(0.0, 65535.0) as u16;
        }
        out
    });

    let image = match image::ImageBuffer::from_raw(width, height, u16_data) {
        Some(img) => img,
        None => {
            return Err(Error::Internal(
                "Failed to allocate 16-bit ImageBuffer".to_string(),
            ))
        }
    };

    Ok(Developed {
        image,
        orientation,
        demosaic,
    })
}

pub fn linear_to_developed(
    width: u32,
    height: u32,
    pixels: &[[f32; 3]],
    orientation: u16,
    demosaic: Demosaic,
) -> Result<Developed, Error> {
    linear_to_developed_with(
        width,
        height,
        pixels,
        orientation,
        demosaic,
        ToneCurve::Base,
    )
}

/// Fully develops raw file bytes as Develop's "None (neutral)" does: on the standard curve rather than
/// the base the looks were fitted on (DV-11, DV-12). Tests compare neutral output against this, so the
/// definition of the neutral picture lives in one place.
pub fn develop_neutral(raw: &[u8], options: &DevelopOptions) -> Result<Developed, Error> {
    let mut linear = develop_linear(raw, options)?;
    frame::apply_camera_geometry(&mut linear, raw);
    let lens_info = crate::media::lens::lens_info(raw);
    let cal = match lens_info {
        Some(ref info) => neutral::calibration_for(&info.make, &info.model),
        None => neutral::NeutralCalibration::default(),
    };
    neutral::apply_neutral(&mut linear.pixels, &cal);
    let mut developed = linear_to_developed_with(
        linear.width,
        linear.height,
        &linear.pixels,
        linear.orientation,
        linear.demosaic,
        ToneCurve::Standard,
    )?;
    sharpen::output_sharpen(&mut developed.image);
    Ok(developed)
}

/// Fully develops raw file bytes into 16-bit ProPhoto RGB image.
pub fn develop(raw: &[u8], options: &DevelopOptions) -> Result<Developed, Error> {
    let linear = develop_linear(raw, options)?;
    linear_to_developed(
        linear.width,
        linear.height,
        &linear.pixels,
        linear.orientation,
        linear.demosaic,
    )
}

/// Converts a 16-bit ProPhoto RGB image into standard 8-bit sRGB for display.
///
/// Steps:
/// 1. ROMM-decodes 16-bit ProPhoto RGB values to linear ProPhoto floats.
/// 2. Applies 3x3 matrix conversion: ProPhoto (D50) -> XYZ -> Bradford D50->D65 -> linear sRGB.
/// 3. Clamps linear sRGB to 0.0..=1.0 (colours outside sRGB gamut are clipped).
/// 4. Applies sRGB transfer function and rounds to u8.
pub fn prophoto_to_srgb8(developed: &Developed) -> image::RgbImage {
    render::render_srgb8_image(developed, None)
}

/// Converts a 16-bit ProPhoto RGB image into 16-bit sRGB in sensor orientation for editing.
pub fn prophoto_to_srgb16(developed: &Developed) -> image::ImageBuffer<image::Rgb<u16>, Vec<u16>> {
    render::render_srgb16_image(developed)
}
