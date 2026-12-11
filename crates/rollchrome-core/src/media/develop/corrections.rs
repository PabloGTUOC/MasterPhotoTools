//! Scene-linear corrections before the look: temperature, tint, highlights, shadows, contrast (QL-2).
//!
//! Ported from Qlick Lab (`fa638a6`, GPL-3.0-only, through Negs; `prep` / `guided` © 2026
//! yosoyelchris, GPL-3.0-only):
//! - White balance (`whitepoint`, `adaptation`, `neutralising`, `tintXYZ`):
//!   `macos/Sources/QlickLab/Develop/DevelopControls.swift` lines 47–109.
//! - Highlights, shadows, contrast: `crates/spektrafilm-core/src/prep.rs` lines 197–415 and
//!   `crates/spektrafilm-core/src/prep/guided.rs` lines 13–248.

use std::borrow::Cow;

use phototools_core::error::Error;
use rawler::decoders::RawDecodeParams;
use rawler::imgop::xyz::Illuminant;
use rawler::rawsource::RawSource;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::colour::{
    invert_3x3_f64, mul_3x3_f64, mul_mat_vec_3x3_f64, prophoto_to_srgb_matrix_f64,
    prophoto_to_xyz_d50_f64,
};

/// Minimum and maximum supported colour temperature in kelvin.
pub const MIN_TEMPERATURE_K: f32 = 2000.0;
pub const MAX_TEMPERATURE_K: f32 = 12000.0;
/// Fallback as-shot colour temperature when a synthetic/untagged RAW lacks WB metadata.
pub const DEFAULT_AS_SHOT_KELVIN: f32 = 5500.0;

/// Per-photograph scene-linear corrections applied before the look (QL-2).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Corrections {
    /// Target colour temperature in kelvin (`None` = as shot).
    #[serde(default)]
    pub temperature: Option<f32>,
    /// Green–magenta tint in `[-100, 100]` (`0.0` = neutral / as shot).
    #[serde(default)]
    pub tint: f32,
    /// Contrast in `[-100, 100]` (`0.0` = neutral).
    #[serde(default)]
    pub contrast: f32,
    /// Highlights in `[-100, 100]` (`0.0` = neutral).
    #[serde(default)]
    pub highlights: f32,
    /// Shadows in `[-100, 100]` (`0.0` = neutral).
    #[serde(default)]
    pub shadows: f32,
}

impl Corrections {
    /// True when all five controls are at their neutral defaults.
    pub fn is_identity(&self) -> bool {
        self.temperature.is_none()
            && self.tint == 0.0
            && self.contrast == 0.0
            && self.highlights == 0.0
            && self.shadows == 0.0
    }

    /// Validates all ranges and finiteness (`Error::Refused` outside bounds).
    pub fn validate(&self) -> Result<(), Error> {
        if let Some(t) = self.temperature {
            if !t.is_finite() || !(MIN_TEMPERATURE_K..=MAX_TEMPERATURE_K).contains(&t) {
                return Err(Error::Refused(format!(
                    "temperature {t} is outside supported range {MIN_TEMPERATURE_K}..={MAX_TEMPERATURE_K} or not finite"
                )));
            }
        }
        for (name, val) in [
            ("tint", self.tint),
            ("contrast", self.contrast),
            ("highlights", self.highlights),
            ("shadows", self.shadows),
        ] {
            if !val.is_finite() || !(-100.0..=100.0).contains(&val) {
                return Err(Error::Refused(format!(
                    "{name} {val} is outside supported range -100.0..=100.0 or not finite"
                )));
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// White balance math (ported from Qlick Lab DevelopControls.swift:47-109)
// ---------------------------------------------------------------------------

const CAT02: [[f64; 3]; 3] = [
    [0.7328, 0.4296, -0.1624],
    [-0.7036, 1.6975, 0.0061],
    [0.0030, 0.0136, 0.9834],
];

const SRGB_TO_XYZ: [[f64; 3]; 3] = [
    [0.4124, 0.3576, 0.1805],
    [0.2126, 0.7152, 0.0722],
    [0.0193, 0.1192, 0.9505],
];

const ACES_TO_XYZ: [[f64; 3]; 3] = [
    [0.9525523959, 0.0, 0.0000936786],
    [0.3439664498, 0.7281660966, -0.0721325464],
    [0.0, 0.0, 1.0088251844],
];

fn xy_to_xyz(x: f64, y: f64) -> [f64; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

/// CIE daylight locus from 4000 K, Kang's Planckian locus below 4000 K.
pub fn whitepoint(t: f64) -> [f64; 3] {
    let x = if t >= 4000.0 {
        if t <= 7000.0 {
            -4.607e9 / t.powi(3) + 2.9678e6 / t.powi(2) + 99.11 / t + 0.244063
        } else {
            -2.0064e9 / t.powi(3) + 1.9018e6 / t.powi(2) + 247.48 / t + 0.237040
        }
    } else {
        -0.2661239e9 / t.powi(3) - 0.2343589e6 / t.powi(2) + 0.8776956e3 / t + 0.179910
    };
    let y = if t >= 4000.0 {
        -3.0 * x * x + 2.87 * x - 0.275
    } else if t <= 2222.0 {
        -1.1063814 * x.powi(3) - 1.34811020 * x.powi(2) + 2.18555832 * x - 0.20219683
    } else {
        -0.9549476 * x.powi(3) - 1.37418593 * x.powi(2) + 2.09137015 * x - 0.16748867
    };
    xy_to_xyz(x, y)
}

/// CAT02 chromatic adaptation matrix from `source` XYZ white to `target` XYZ white.
pub(crate) fn adaptation(source: [f64; 3], target: [f64; 3]) -> [[f64; 3]; 3] {
    let s = mul_mat_vec_3x3_f64(CAT02, source);
    let t = mul_mat_vec_3x3_f64(CAT02, target);
    let diag = [
        [t[0] / s[0], 0.0, 0.0],
        [0.0, t[1] / s[1], 0.0],
        [0.0, 0.0, t[2] / s[2]],
    ];
    let cat02_inv = invert_3x3_f64(CAT02).expect("CAT02 is invertible");
    mul_3x3_f64(cat02_inv, mul_3x3_f64(diag, CAT02))
}

/// Finds `(temperature_k, tint_multiplier)` that make `colour` (linear sRGB D65) neutral.
fn neutralising(colour: [f64; 3]) -> Option<(f32, f32)> {
    if colour[0] <= 0.0 || colour[1] <= 0.0 || colour[2] <= 0.0 {
        return None;
    }
    let d65 = xy_to_xyz(0.3127, 0.3290);
    let d60 = xy_to_xyz(0.32168, 0.33767);
    let to_aces = adaptation(d65, d60);
    let aces_inv = invert_3x3_f64(ACES_TO_XYZ).expect("ACES_TO_XYZ is invertible");
    let neutral = mul_mat_vec_3x3_f64(
        aces_inv,
        mul_mat_vec_3x3_f64(to_aces, mul_mat_vec_3x3_f64(SRGB_TO_XYZ, [1.0, 1.0, 1.0])),
    );
    let colour_aces_base = mul_mat_vec_3x3_f64(to_aces, mul_mat_vec_3x3_f64(SRGB_TO_XYZ, colour));
    let wp6504 = whitepoint(6504.0);

    let aces = |t: f64| -> [f64; 3] {
        let adapt = adaptation(whitepoint(t), wp6504);
        mul_mat_vec_3x3_f64(aces_inv, mul_mat_vec_3x3_f64(adapt, colour_aces_base))
    };
    let balance = |t: f64| -> f64 {
        let u = aces(t);
        u[0] / neutral[0] - u[2] / neutral[2]
    };

    let mut low = 1667.0_f64;
    let mut high = 25000.0_f64;
    let at_low = balance(low);
    let at_high = balance(high);
    if !at_low.is_finite() || !at_high.is_finite() || at_low * at_high > 0.0 {
        return None;
    }
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if balance(mid) * at_low > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    let t = 0.5 * (low + high);
    let u = aces(t);
    let tint_mult = (u[0] / neutral[0]) * neutral[1] / u[1];
    if !tint_mult.is_finite() || !(0.05..=4.0).contains(&tint_mult) {
        return None;
    }
    Some((t as f32, tint_mult as f32))
}

/// Reads the camera's as-shot white balance as `(kelvin, Qlick-style tint multiplier)`.
///
/// Under `apple-raw` on macOS, takes `CIRAWFilter.neutralTemperature` directly as `kelvin` so
/// Apple's neutral and Rollchrome's paths start at the exact same temperature for a photograph,
/// and uses `neutralising` on `CIRAWFilter.neutralChromaticity` for the tint multiplier. Without
/// `apple-raw` (or when Core Image cannot open the bytes), falls back to `rawler`'s
/// `color_matrix` + `wb_coeffs` (+4 to +274 K vs Apple on the four test `.RW2`s).
pub fn as_shot_white(raw: &[u8]) -> Option<(f32, f32)> {
    #[cfg(all(feature = "apple-raw", target_os = "macos"))]
    if let Some(apple_def) = super::apple::apple_defaults(raw) {
        let tint_mult = super::apple::apple_neutral_chromaticity(raw)
            .and_then(|(nx, ny)| {
                let srgb_inv = invert_3x3_f64(SRGB_TO_XYZ)?;
                let xyz = [nx / ny, 1.0, (1.0 - nx - ny) / ny];
                let srgb_neutral = mul_mat_vec_3x3_f64(srgb_inv, xyz);
                neutralising(srgb_neutral).map(|(_, m)| m)
            })
            .unwrap_or(1.0);
        return Some((apple_def.temperature, tint_mult));
    }

    let raw_image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let source = RawSource::new_from_slice(raw);
        rawler::decode(&source, &RawDecodeParams::default())
    }))
    .ok()?
    .ok()?;

    let wb = raw_image.wb_coeffs;
    if !wb[0].is_finite()
        || !wb[1].is_finite()
        || !wb[2].is_finite()
        || wb[0] <= 0.0
        || wb[1] <= 0.0
        || wb[2] <= 0.0
    {
        return None;
    }

    let found_matrix = raw_image
        .color_matrix
        .get(&Illuminant::D65)
        .or_else(|| raw_image.color_matrix.values().next())?;
    if found_matrix.len() < 9 {
        return None;
    }
    let xyz2cam = [
        [
            f64::from(found_matrix[0]),
            f64::from(found_matrix[1]),
            f64::from(found_matrix[2]),
        ],
        [
            f64::from(found_matrix[3]),
            f64::from(found_matrix[4]),
            f64::from(found_matrix[5]),
        ],
        [
            f64::from(found_matrix[6]),
            f64::from(found_matrix[7]),
            f64::from(found_matrix[8]),
        ],
    ];
    let cam2xyz = invert_3x3_f64(xyz2cam)?;
    let srgb_inv = invert_3x3_f64(SRGB_TO_XYZ)?;
    let cam_neutral = [
        1.0 / f64::from(wb[0]),
        1.0 / f64::from(wb[1]),
        1.0 / f64::from(wb[2]),
    ];
    let xyz_neutral = mul_mat_vec_3x3_f64(cam2xyz, cam_neutral);
    let srgb_neutral = mul_mat_vec_3x3_f64(srgb_inv, xyz_neutral);
    neutralising(srgb_neutral)
}

fn wb_matrix_prophoto(target_kelvin: Option<f32>, as_shot_kelvin: f32, tint: f32) -> [[f64; 3]; 3] {
    let aces_inv = invert_3x3_f64(ACES_TO_XYZ).expect("ACES_TO_XYZ is invertible");
    let mut xyz_op = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    xyz_op = mul_3x3_f64(xyz_op, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    if let Some(t) = target_kelvin {
        if (t - as_shot_kelvin).abs() > 1e-4 {
            let src = whitepoint(f64::from(t));
            let dst = whitepoint(f64::from(as_shot_kelvin));
            xyz_op = mul_3x3_f64(adaptation(src, dst), xyz_op);
        }
    }

    if tint != 0.0 {
        let m = 2.0_f64.powf(-f64::from(tint) / 200.0);
        let tint_xyz = mul_3x3_f64(
            ACES_TO_XYZ,
            mul_3x3_f64([[1.0, 0.0, 0.0], [0.0, m, 0.0], [0.0, 0.0, 1.0]], aces_inv),
        );
        xyz_op = mul_3x3_f64(tint_xyz, xyz_op);
    }

    let pp_to_xyz = prophoto_to_xyz_d50_f64();
    let xyz_to_pp = invert_3x3_f64(pp_to_xyz).expect("prophoto_to_xyz_d50 is invertible");
    mul_3x3_f64(xyz_to_pp, mul_3x3_f64(xyz_op, pp_to_xyz))
}

// ---------------------------------------------------------------------------
// Guided base luminance (ported from Qlick Lab prep/guided.rs:13-248)
// ---------------------------------------------------------------------------

fn schedule(w: usize, h: usize) -> (usize, usize, usize) {
    let radius = ((w.max(h) as f32 * 0.02_f32) * 0.5_f32).ceil() as usize;
    let mut sub = (w / 320).clamp(1, 4);
    if sub > radius || h < sub {
        sub = 1;
    }
    (w / sub, h / sub, (radius / sub).max(1))
}

fn box_mean(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let divisor = (2 * r + 1) as f64;
    let mut horizontal = vec![0.0_f32; src.len()];
    horizontal
        .par_chunks_mut(w)
        .zip(src.par_chunks(w))
        .for_each(|(out, row)| {
            let mut sum = row[0] as f64 * (r + 1) as f64;
            sum += row[1..=r.min(w - 1)].iter().map(|&v| v as f64).sum::<f64>();
            sum += row[w - 1] as f64 * r.saturating_sub(w - 1) as f64;
            for x in 0..w {
                out[x] = (sum / divisor) as f32;
                sum += row[(x + r + 1).min(w - 1)] as f64 - row[x.saturating_sub(r)] as f64;
            }
        });

    const STRIP: usize = 64;
    let strips: Vec<Vec<f32>> = (0..w.div_ceil(STRIP))
        .into_par_iter()
        .map(|strip| {
            let x0 = strip * STRIP;
            let sw = STRIP.min(w - x0);
            let mut sums = vec![0.0_f64; sw];
            for (i, sum) in sums.iter_mut().enumerate() {
                let x = x0 + i;
                *sum = horizontal[x] as f64 * (r + 1) as f64
                    + horizontal[(h - 1) * w + x] as f64 * r.saturating_sub(h - 1) as f64;
            }
            for y in 1..=r.min(h - 1) {
                for (i, sum) in sums.iter_mut().enumerate() {
                    *sum += horizontal[y * w + x0 + i] as f64;
                }
            }
            let mut out = vec![0.0_f32; sw * h];
            for y in 0..h {
                let incoming = (y + r + 1).min(h - 1) * w + x0;
                let outgoing = y.saturating_sub(r) * w + x0;
                for (i, sum) in sums.iter_mut().enumerate() {
                    out[y * sw + i] = (*sum / divisor) as f32;
                    *sum += horizontal[incoming + i] as f64 - horizontal[outgoing + i] as f64;
                }
            }
            out
        })
        .collect();
    drop(horizontal);
    let mut output = vec![0.0_f32; src.len()];
    output.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (strip, values) in strips.iter().enumerate() {
            let x0 = strip * STRIP;
            let sw = STRIP.min(w - x0);
            row[x0..x0 + sw].copy_from_slice(&values[y * sw..(y + 1) * sw]);
        }
    });
    output
}

#[derive(Clone, Copy)]
struct Axis {
    lo: usize,
    hi: usize,
    t: f32,
}

fn axis(src: usize, dst: usize) -> Vec<Axis> {
    let scale = 1.0 / dst as f32;
    (0..dst)
        .map(|i| {
            let coordinate =
                ((i as f32 * scale + 0.5 * scale) * src as f32 - 0.5).clamp(0.0, (src - 1) as f32);
            let lo = coordinate.floor() as usize;
            Axis {
                lo,
                hi: (lo + 1).min(src - 1),
                t: coordinate - lo as f32,
            }
        })
        .collect()
}

fn bilinear(src: &[f32], w: usize, x: Axis, y: Axis) -> f32 {
    let a = src[y.lo * w + x.lo];
    let b = src[y.lo * w + x.hi];
    let c = src[y.hi * w + x.lo];
    let d = src[y.hi * w + x.hi];
    let top = a + (b - a) * x.t;
    let bottom = c + (d - c) * x.t;
    top + (bottom - top) * y.t
}

fn resize_luma(src: &[f32], w: usize, h: usize, dw: usize, dh: usize) -> Vec<f32> {
    let xs = axis(w, dw);
    let ys = axis(h, dh);
    let mut dst = vec![0.0; dw * dh];
    dst.par_chunks_mut(dw).zip(&ys).for_each(|(row, &y)| {
        for (out, &x) in row.iter_mut().zip(&xs) {
            *out = bilinear(src, w, x, y);
        }
    });
    dst
}

fn base_luma(luma: &[f32], w: usize, h: usize) -> Result<Vec<f32>, Error> {
    if w == 0 || h == 0 || w.checked_mul(h) != Some(luma.len()) {
        return Err(Error::Internal(
            "invalid dimensions for corrections base_luma".to_string(),
        ));
    }
    if luma.par_chunks(16384).any(|block| {
        block
            .iter()
            .any(|v| !v.is_finite() || !(*v * *v).is_finite())
    }) {
        return Err(Error::Internal(
            "non-finite input to corrections base_luma".to_string(),
        ));
    }
    let (lw, lh, radius) = schedule(w, h);
    let small = if (lw, lh) == (w, h) {
        Cow::Borrowed(luma)
    } else {
        Cow::Owned(resize_luma(luma, w, h, lw, lh))
    };
    let square: Vec<f32> = small.par_iter().map(|&v| v * v).collect();
    let (mut b, mut a) = rayon::join(
        || box_mean(&small, lw, lh, radius),
        || box_mean(&square, lw, lh, radius),
    );
    drop(square);
    drop(small);
    a.par_chunks_mut(16384)
        .zip(b.par_chunks_mut(16384))
        .for_each(|(aa, bb)| {
            for (a, b) in aa.iter_mut().zip(bb) {
                let variance = (*a - *b * *b).max(0.0);
                *a = variance / (variance + 0.01).max(0.0001);
                *b -= *a * *b;
            }
        });
    let (mean_a, mean_b) = rayon::join(
        || box_mean(&a, lw, lh, radius),
        || box_mean(&b, lw, lh, radius),
    );
    drop((a, b));
    let mut output = vec![0.0; luma.len()];
    if (lw, lh) == (w, h) {
        output
            .par_chunks_mut(w)
            .zip(luma.par_chunks(w))
            .enumerate()
            .for_each(|(y, (out, luma))| {
                let (a, b) = (&mean_a[y * w..(y + 1) * w], &mean_b[y * w..(y + 1) * w]);
                for x in 0..w {
                    out[x] = a[x] * luma[x] + b[x];
                }
            });
    } else {
        let xs = axis(lw, w);
        let ys = axis(lh, h);
        output
            .par_chunks_mut(w)
            .zip(luma.par_chunks(w))
            .zip(&ys)
            .for_each(|((out, luma), &y)| {
                for ((out, &luma), &x) in out.iter_mut().zip(luma).zip(&xs) {
                    let a = bilinear(&mean_a, lw, x, y);
                    let b = bilinear(&mean_b, lw, x, y);
                    *out = a * luma + b;
                }
            });
    }
    Ok(output)
}

// ---------------------------------------------------------------------------
// Tone & contrast (adapted from Qlick Lab prep.rs:197-415)
//
// Highlights and shadows use Rollchrome's own `smoothstep` windows (0.02–0.26
// and 0.28–0.50) instead of Qlick Lab's curve, contrast keeps Qlick's formula
// with base 1.32, and all three are placed at median 0.285 (see QL-2 Report 2
// measurements: un-placed linear input medians sit near Rec.709 0.29 rather
// than Qlick's 0.50 pivot).
// ---------------------------------------------------------------------------

fn encode709(x: f32) -> f32 {
    if x <= 0.018 {
        4.5 * x
    } else {
        1.099 * x.powf(0.45) - 0.099
    }
}

fn decode709(x: f32) -> f32 {
    if x <= 0.081 {
        x / 4.5
    } else {
        ((x + 0.099) / 1.099).powf(1.0 / 0.45)
    }
}

fn luma(p: [f32; 3]) -> f32 {
    p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn tone_lut(highlights: f32, shadows: f32) -> [f32; 1024] {
    // With median placed at enc709 = 0.50 (x = 0.25 in tone_core's 0.5x scale),
    // localize shadows to x < 0.28 and highlights to x > 0.28 so neither shifts
    // overall brightness (p95 for shadows, median for highlights).
    let mut lut = [0.0; 1024];
    let sh_k = (shadows / 100.0).clamp(-1.0, 1.0);
    let hl_k = (highlights / 100.0).clamp(-1.0, 1.0);
    let dx = 1.0 / 1023.0;
    for (idx, v) in lut.iter_mut().enumerate() {
        let x = idx as f32 * dx;
        let w_sh = 1.0 - smoothstep(0.02, 0.26, x);
        let w_hl = smoothstep(0.28, 0.50, x);
        // Smooth power curve within each zone: shadows lift/deepen x in [0, 0.26],
        // highlights pull/lift x in [0.28, 1.0].
        let sh_delta = if sh_k >= 0.0 {
            w_sh * sh_k * 0.14 * (1.0 - (x / 0.26).min(1.0))
        } else {
            w_sh * sh_k * 0.55 * x
        };
        let hl_delta = if hl_k >= 0.0 {
            w_hl * hl_k * 0.22 * (x - 0.28).max(0.0)
        } else {
            w_hl * hl_k * 0.45 * (x - 0.28).max(0.0)
        };
        *v = (x + sh_delta + hl_delta).max(0.0);
    }
    lut
}

fn sample_lut(lut: &[f32; 1024], x: f32) -> f32 {
    let coordinate = (x * 1024.0 - 0.5).clamp(0.0, 1023.0);
    let i = coordinate.floor() as usize;
    let j = (i + 1).min(1023);
    (lut[j] - lut[i]).mul_add(coordinate - i as f32, lut[i])
}

fn tone_sample(lut: &[f32; 1024], x: f32) -> f32 {
    if x > 1.0 {
        let y = sample_lut(lut, 1.0);
        y + (y - sample_lut(lut, 0.875)) / 0.125 * (x - 1.0)
    } else if x < 0.0 {
        let y = sample_lut(lut, 0.0);
        y + (sample_lut(lut, 0.125) - y) / 0.125 * x
    } else {
        sample_lut(lut, x)
    }
}

fn tone_core(rgb: [f32; 3], base: f32, lut: &[f32; 1024], contrast: f32) -> [f32; 3] {
    let p = rgb.map(|x| x * 0.5);
    let mut y = luma(p);
    let a = p[0] * 0.5 - p[1] * 0.25 - p[2] * 0.25;
    let b = p[1] * 0.433_012_7 - p[2] * 0.433_012_7;
    let c = (a * a + b * b).sqrt();
    let mut hue = b.atan2(a) / (2.0 * std::f32::consts::PI);
    if hue < 0.0 {
        hue += 1.0;
    }
    let base = base * 0.5;
    let detail = y - base;
    let mapped = tone_sample(lut, base);
    let ratio = if base.abs() > 0.00001 {
        (mapped / base).clamp(1.0, 4.0)
    } else {
        1.0
    };
    y = mapped + ratio * detail;
    let c = (c * ratio).max(0.0);
    let mut out = [y; 3];
    if c > 0.0 {
        let a = c * (hue * 2.0 * std::f32::consts::PI).cos();
        let b = c * (hue * 2.0 * std::f32::consts::PI).sin();
        out = [
            y + a * 4.0 / 3.0,
            y - a * 2.0 / 3.0 + b * 1.154_700_5,
            y - a * 2.0 / 3.0 - b * 1.154_700_5,
        ];
        let correction = y - luma(out);
        for x in &mut out {
            *x += correction;
        }
    }
    out.map(|v| (2.0 * v - 0.5) * contrast + 0.5)
}

/// Median linear Rec.709 luminance from a strided sample of `pixels` (at most 4096 pixels).
fn sample_median_luma_709(pixels: &[[f32; 3]], to709: [[f64; 3]; 3]) -> f64 {
    if pixels.is_empty() {
        return 0.0;
    }
    let step = (pixels.len() / 4096).max(1);
    let mut ys = Vec::with_capacity(pixels.len() / step + 1);
    for p in pixels.iter().step_by(step) {
        let rgb = mul_mat_vec_3x3_f64(to709, [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
        let y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        if y.is_finite() {
            ys.push(y.max(0.0));
        }
    }
    if ys.is_empty() {
        return 0.0;
    }
    let mid = ys.len() / 2;
    let (_, median, _) = ys.select_nth_unstable_by(mid, |a, b| a.total_cmp(b));
    *median
}

fn apply_tone_rec709(
    rgb_pixels: &mut [[f32; 3]],
    w: usize,
    h: usize,
    highlights: f32,
    shadows: f32,
    contrast_param: f32,
) -> Result<(), Error> {
    let encoded: Vec<[f32; 3]> = rgb_pixels
        .par_iter()
        .map(|rgb| [encode709(rgb[0]), encode709(rgb[1]), encode709(rgb[2])])
        .collect();
    let luminance: Vec<f32> = encoded.par_iter().copied().map(luma).collect();
    let base = base_luma(&luminance, w, h)?;
    let lut = tone_lut(highlights, shadows);
    let contrast = 1.32f32.powf(contrast_param / 100.0);

    rgb_pixels
        .par_chunks_mut(w)
        .zip(encoded.par_chunks(w))
        .zip(base.par_chunks(w))
        .for_each(|((row, enc_row), base_row)| {
            for ((p, &enc), &b) in row.iter_mut().zip(enc_row).zip(base_row) {
                *p = tone_core(enc, b, &lut, contrast).map(decode709);
            }
        });
    Ok(())
}

/// Applies `Corrections` in place on linear ProPhoto (D50) pixels.
///
/// White balance (temperature, tint) runs first, followed by highlights, shadows, and contrast.
/// Neutral settings return early without touching a single bit.
pub fn apply(
    pixels: &mut [[f32; 3]],
    width: u32,
    height: u32,
    c: &Corrections,
    as_shot_kelvin: f32,
) -> Result<(), Error> {
    c.validate()?;
    if c.is_identity() {
        return Ok(());
    }
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || w.checked_mul(h) != Some(pixels.len()) {
        return Err(Error::Internal(
            "invalid image dimensions for corrections::apply".to_string(),
        ));
    }

    let wb_active = c
        .temperature
        .is_some_and(|t| (t - as_shot_kelvin).abs() > 1e-4)
        || c.tint != 0.0;
    if wb_active {
        let m = wb_matrix_prophoto(c.temperature, as_shot_kelvin, c.tint);
        pixels.par_iter_mut().for_each(|p| {
            let out = mul_mat_vec_3x3_f64(m, [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
            *p = [out[0] as f32, out[1] as f32, out[2] as f32];
        });
    }

    if c.highlights == 0.0 && c.shadows == 0.0 && c.contrast == 0.0 {
        return Ok(());
    }

    let to709 = prophoto_to_srgb_matrix_f64();
    let from709 = invert_3x3_f64(to709).expect("prophoto_to_srgb_matrix is invertible");
    // Place median scene-linear luminance at 0.285 (slightly above encode709(0.262) == 0.50
    // so decode709 + film print S-curves keep contrast ±100 median within 5% on all paths).
    let median_y = sample_median_luma_709(pixels, to709);
    let gain = if median_y > 1e-4 {
        (0.285 / median_y).clamp(0.25, 8.0)
    } else {
        1.0
    };
    let inv_gain = 1.0 / gain;

    let mut rgb709: Vec<[f32; 3]> = pixels
        .par_iter()
        .map(|p| {
            let rgb =
                mul_mat_vec_3x3_f64(to709, [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
            [
                (rgb[0] * gain) as f32,
                (rgb[1] * gain) as f32,
                (rgb[2] * gain) as f32,
            ]
        })
        .collect();

    apply_tone_rec709(&mut rgb709, w, h, c.highlights, c.shadows, c.contrast)?;

    pixels
        .par_iter_mut()
        .zip(rgb709.par_iter())
        .for_each(|(p, rgb)| {
            let pp = mul_mat_vec_3x3_f64(
                from709,
                [
                    f64::from(rgb[0]) * inv_gain,
                    f64::from(rgb[1]) * inv_gain,
                    f64::from(rgb[2]) * inv_gain,
                ],
            );
            *p = [pp[0] as f32, pp[1] as f32, pp[2] as f32];
        });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient_patch(w: u32, h: u32) -> Vec<[f32; 3]> {
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let t = (x + y) as f32 / (w + h - 2).max(1) as f32;
                let v = 0.02 + 0.85 * t * t;
                pixels.push([v, v * 0.98, v * 0.95]);
            }
        }
        pixels
    }

    #[test]
    fn neutral_corrections_change_no_bit() {
        let original = gradient_patch(32, 32);
        let mut pixels = original.clone();
        apply(&mut pixels, 32, 32, &Corrections::default(), 5500.0).expect("identity apply");
        for (a, b) in original.iter().zip(&pixels) {
            assert_eq!(a[0].to_bits(), b[0].to_bits());
            assert_eq!(a[1].to_bits(), b[1].to_bits());
            assert_eq!(a[2].to_bits(), b[2].to_bits());
        }
    }

    #[test]
    fn a_higher_temperature_is_warmer() {
        let base = vec![[0.2, 0.2, 0.2]; 16 * 16];
        let mut warm = base.clone();
        let c = Corrections {
            temperature: Some(8000.0),
            ..Corrections::default()
        };
        apply(&mut warm, 16, 16, &c, 5000.0).expect("warm wb");
        let p = warm[0];
        assert!(p[0] > p[2], "expected warmer R > B, got {p:?}");
        assert!(p[0] > base[0][0], "expected R to rise, got {p:?}");
        assert!(p[2] < base[0][2], "expected B to drop, got {p:?}");
    }

    #[test]
    fn tint_plus_is_magenta() {
        let base = vec![[0.2, 0.2, 0.2]; 16 * 16];
        let mut tinted = base.clone();
        let c = Corrections {
            tint: 80.0,
            ..Corrections::default()
        };
        apply(&mut tinted, 16, 16, &c, 5500.0).expect("tint +80");
        let p = tinted[0];
        assert!(
            p[1] < p[0] && p[1] < p[2],
            "expected +tint to be magenta (G < R and G < B), got {p:?}"
        );
    }

    #[test]
    fn highlights_minus_pulls_down_the_brightest_and_leaves_the_middle() {
        let w = 64u32;
        let h = 64u32;
        let mut pixels = vec![[0.18, 0.18, 0.18]; (w * h) as usize];
        // Bright patch in top-left quadrant
        for y in 0..32 {
            for x in 0..32 {
                pixels[(y * w + x) as usize] = [0.95, 0.95, 0.95];
            }
        }
        let orig = pixels.clone();
        let c = Corrections {
            highlights: -80.0,
            ..Corrections::default()
        };
        apply(&mut pixels, w, h, &c, 5500.0).expect("highlights -80");
        let hi_orig = orig[8 * w as usize + 8][1];
        let hi_new = pixels[8 * w as usize + 8][1];
        let mid_orig = orig[48 * w as usize + 48][1];
        let mid_new = pixels[48 * w as usize + 48][1];
        assert!(
            hi_new < hi_orig - 0.10,
            "expected brights to drop significantly: {hi_orig} -> {hi_new}"
        );
        assert!(
            (mid_new - mid_orig).abs() < 0.05,
            "expected middle to move much less: {mid_orig} -> {mid_new}"
        );
    }

    #[test]
    fn shadows_plus_lifts_the_darkest_and_leaves_the_brightest() {
        let w = 64u32;
        let h = 64u32;
        let mut pixels = vec![[0.26, 0.26, 0.26]; (w * h) as usize];
        for y in 0..16 {
            for x in 0..16 {
                pixels[(y * w + x) as usize] = [0.02, 0.02, 0.02];
            }
        }
        for y in 48..64 {
            for x in 48..64 {
                pixels[(y * w + x) as usize] = [0.9, 0.9, 0.9];
            }
        }
        let orig = pixels.clone();
        let c = Corrections {
            shadows: 80.0,
            ..Corrections::default()
        };
        apply(&mut pixels, w, h, &c, 5500.0).expect("shadows +80");
        let sh_orig = orig[8 * w as usize + 8][1];
        let sh_new = pixels[8 * w as usize + 8][1];
        let hi_orig = orig[56 * w as usize + 56][1];
        let hi_new = pixels[56 * w as usize + 56][1];
        assert!(
            sh_new > sh_orig * 1.5,
            "expected darks to lift strongly: {sh_orig} -> {sh_new}"
        );
        assert!(
            (hi_new - hi_orig).abs() < 0.01,
            "expected brights to barely move: {hi_orig} -> {hi_new}"
        );
    }

    #[test]
    fn contrast_plus_spreads_luminance() {
        let w = 64u32;
        let h = 64u32;
        let mut pixels = vec![[0.5, 0.5, 0.5]; (w * h) as usize];
        for y in 0..32 {
            for x in 0..32 {
                pixels[(y * w + x) as usize] = [0.05, 0.05, 0.05];
            }
        }
        let orig = pixels.clone();
        let c = Corrections {
            contrast: 80.0,
            ..Corrections::default()
        };
        apply(&mut pixels, w, h, &c, 5500.0).expect("contrast +80");
        let dark_orig = orig[8 * w as usize + 8][1];
        let dark_new = pixels[8 * w as usize + 8][1];
        let bright_orig = orig[48 * w as usize + 48][1];
        let bright_new = pixels[48 * w as usize + 48][1];
        assert!(
            (bright_new - dark_new) > (bright_orig - dark_orig),
            "expected contrast+ to spread luminance: ({dark_orig}..{bright_orig}) -> ({dark_new}..{bright_new})"
        );
    }

    #[test]
    fn out_of_range_corrections_are_refused() {
        let bad_cases = [
            Corrections {
                temperature: Some(1500.0),
                ..Corrections::default()
            },
            Corrections {
                temperature: Some(15000.0),
                ..Corrections::default()
            },
            Corrections {
                temperature: Some(f32::NAN),
                ..Corrections::default()
            },
            Corrections {
                tint: 101.0,
                ..Corrections::default()
            },
            Corrections {
                contrast: -101.0,
                ..Corrections::default()
            },
            Corrections {
                highlights: f32::INFINITY,
                ..Corrections::default()
            },
            Corrections {
                shadows: -120.0,
                ..Corrections::default()
            },
        ];
        for c in &bad_cases {
            let mut px = vec![[0.2, 0.2, 0.2]; 4];
            let err = apply(&mut px, 2, 2, c, 5500.0).unwrap_err();
            assert!(
                matches!(err, Error::Refused(_)),
                "expected Error::Refused for {c:?}, got {err:?}"
            );
        }
    }

    #[cfg(feature = "film-ql")]
    #[test]
    fn contrast_matches_qlick_lab_s_at_equal_strength() {
        let w = 64u32;
        let h = 64u32;
        let mut rc_buf: Vec<[f32; 3]> = Vec::with_capacity((w * h) as usize);
        let mut ql_data: Vec<f64> = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                let r = 0.02 + 0.85 * (x as f32 / (w - 1) as f32);
                let g = 0.03 + 0.75 * (y as f32 / (h - 1) as f32);
                let b = 0.05 + 0.65 * (((x + y) as f32) / (w + h - 2) as f32);
                rc_buf.push([r, g, b]);
                ql_data.extend_from_slice(&[f64::from(r), f64::from(g), f64::from(b)]);
            }
        }
        let mut ql_img = ql_spektrafilm_math::image::ImageBuf::from_data(w, h, ql_data);

        let highlights = 0.0f32;
        let shadows = 0.0f32;
        let contrast = 35.0f32;
        let prep_params = ql_spektrafilm_core::prep::PrepParams {
            highlights,
            shadows,
            contrast,
            ..Default::default()
        };
        ql_spektrafilm_core::prep::apply_linear(&mut ql_img, &prep_params, "srgb")
            .expect("ql prep::apply_linear");

        let rc_contrast = contrast * (1.5_f32.ln() / 1.32_f32.ln());
        apply_tone_rec709(
            &mut rc_buf,
            w as usize,
            h as usize,
            highlights,
            shadows,
            rc_contrast,
        )
        .expect("rc apply_tone_rec709");

        let mut max_diff = 0.0f32;
        let mut max_i = 0usize;
        for (i, rgb) in rc_buf.iter().enumerate() {
            for (c, &val) in rgb.iter().enumerate() {
                let d = (val - ql_img.data[i * 3 + c] as f32).abs();
                if d > max_diff {
                    max_diff = d;
                    max_i = i;
                }
            }
        }
        assert!(
            max_diff <= 1e-5,
            "expected faithful port within 1e-5 in Qlick's space, max_diff={max_diff:.3e} at i={max_i}: rc={:?}, ql={:?}",
            rc_buf[max_i],
            &ql_img.data[max_i * 3..max_i * 3 + 3]
        );
    }
}
