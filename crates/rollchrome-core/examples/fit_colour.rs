//! Fits a camera's neutral 3x3 ProPhoto colour matrix against Apple's rendering (`sips`).
//!
//! cargo run --release -p rollchrome-core --example fit_colour -- <apple_srgb dir> <exposure_ev> <shoulder_knee> <raw files...>
//!
//! Trains on all given RAW files (exclude outliers like P1100539 and P1100560 on the command line),
//! solving least squares `target ≈ M · ours` in pre-curve linear ProPhoto with each row summing to 1.

use image::GenericImageView;
use rollchrome_core::media::develop::colour::srgb_to_prophoto_matrix;
use rollchrome_core::media::develop::tone::standard_tone_inverse;
use rollchrome_core::media::segment::to_upright;
use rollchrome_core::tools::develop::develop_neutral_linear;
use std::path::Path;

const PROPHOTO_Y: [f64; 3] = [0.288_040, 0.711_874, 0.000_086];

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(p: [f64; 3]) -> f64 {
    PROPHOTO_Y[0] * p[0] + PROPHOTO_Y[1] * p[1] + PROPHOTO_Y[2] * p[2]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        eprintln!(
            "usage: fit_colour <apple_srgb dir> <exposure_ev> <shoulder_knee> <raw files...>"
        );
        std::process::exit(2);
    }
    let apple_dir = Path::new(&args[0]);
    let exposure_ev: f32 = args[1].parse()?;
    let shoulder_knee: f64 = args[2].parse()?;
    let exp_scale = 2.0f32.powf(exposure_ev);
    let srgb_to_prophoto = srgb_to_prophoto_matrix();

    // 2x2 normal equations per row: [a00, a01, a11, b0, b1]
    let mut eq = [[0.0f64; 5]; 3];
    let mut total_blocks = 0usize;

    for file in &args[3..] {
        let path = Path::new(file);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("a file without a name")?;
        let raw = std::fs::read(path)?;
        let (mut linear, _warnings) = develop_neutral_linear(&raw)?;
        for p in &mut linear.pixels {
            p[0] *= exp_scale;
            p[1] *= exp_scale;
            p[2] *= exp_scale;
        }

        let ref_path = apple_dir.join(format!("{stem}.tif"));
        let ref_img = image::open(&ref_path)?;
        let (rw, rh) = ref_img.dimensions();
        let (up_w, up_h, ours_pixels) = if rw == linear.width && rh == linear.height {
            (linear.width, linear.height, linear.pixels)
        } else if linear.orientation <= 1 {
            return Err(format!(
                "{stem}: dimension mismatch ours {}x{} vs apple {}x{}",
                linear.width, linear.height, rw, rh
            )
            .into());
        } else {
            let mut flat = Vec::with_capacity(linear.pixels.len() * 3);
            for p in &linear.pixels {
                flat.push(p[0]);
                flat.push(p[1]);
                flat.push(p[2]);
            }
            let img = image::ImageBuffer::<image::Rgb<f32>, Vec<f32>>::from_raw(
                linear.width,
                linear.height,
                flat,
            )
            .ok_or("failed to build f32 image buffer")?;
            let upright = to_upright(&img, linear.orientation as u32);
            let w = upright.width();
            let h = upright.height();
            if rw != w || rh != h {
                return Err(format!(
                    "{stem}: dimension mismatch ours {}x{} vs apple {}x{}",
                    w, h, rw, rh
                )
                .into());
            }
            let raw_f32 = upright.into_raw();
            let mut px = Vec::with_capacity((w * h) as usize);
            for c in raw_f32.as_chunks::<3>().0 {
                px.push([c[0], c[1], c[2]]);
            }
            (w, h, px)
        };
        let ref_rgb = ref_img.to_rgb16();
        let mut target_pixels = Vec::with_capacity((rw * rh) as usize);
        for p in ref_rgb.pixels() {
            let sr = srgb_to_linear(p[0] as f32 / 65535.0);
            let sg = srgb_to_linear(p[1] as f32 / 65535.0);
            let sb = srgb_to_linear(p[2] as f32 / 65535.0);
            let pr = srgb_to_prophoto[0][0] * sr
                + srgb_to_prophoto[0][1] * sg
                + srgb_to_prophoto[0][2] * sb;
            let pg = srgb_to_prophoto[1][0] * sr
                + srgb_to_prophoto[1][1] * sg
                + srgb_to_prophoto[1][2] * sb;
            let pb = srgb_to_prophoto[2][0] * sr
                + srgb_to_prophoto[2][1] * sg
                + srgb_to_prophoto[2][2] * sb;
            target_pixels.push([
                standard_tone_inverse(pr),
                standard_tone_inverse(pg),
                standard_tone_inverse(pb),
            ]);
        }

        let w = up_w as usize;
        let h = up_h as usize;
        let (bx, by) = if w >= h {
            (96usize, 64usize)
        } else {
            (64usize, 96usize)
        };
        let mut kept = 0usize;

        for yi in 0..by {
            let y0 = yi * h / by;
            let y1 = (yi + 1) * h / by;
            for xi in 0..bx {
                let x0 = xi * w / bx;
                let x1 = (xi + 1) * w / bx;
                let mut sum_o = [0.0f64; 3];
                let mut sum_t = [0.0f64; 3];
                let mut sum_t2 = [0.0f64; 3];
                let mut count = 0usize;
                for y in y0..y1 {
                    let row_off = y * w;
                    for x in x0..x1 {
                        let idx = row_off + x;
                        let o = ours_pixels[idx];
                        let t = target_pixels[idx];
                        for c in 0..3 {
                            sum_o[c] += o[c] as f64;
                            let tv = t[c] as f64;
                            sum_t[c] += tv;
                            sum_t2[c] += tv * tv;
                        }
                        count += 1;
                    }
                }
                if count == 0 {
                    continue;
                }
                let n = count as f64;
                let mean_o = [sum_o[0] / n, sum_o[1] / n, sum_o[2] / n];
                let mean_t = [sum_t[0] / n, sum_t[1] / n, sum_t[2] / n];
                let mut flat = true;
                for c in 0..3 {
                    let var = (sum_t2[c] / n - mean_t[c] * mean_t[c]).max(0.0);
                    if var.sqrt() >= 0.05 {
                        flat = false;
                        break;
                    }
                }
                if !flat {
                    continue;
                }
                let max_o = mean_o[0].max(mean_o[1]).max(mean_o[2]);
                let max_t = mean_t[0].max(mean_t[1]).max(mean_t[2]);
                if max_o >= shoulder_knee || max_t >= shoulder_knee {
                    continue;
                }
                if luminance(mean_o) <= 0.01 || luminance(mean_t) <= 0.01 {
                    continue;
                }

                let dx0 = mean_o[0] - mean_o[2];
                let dx1 = mean_o[1] - mean_o[2];
                for (row, eq_row) in eq.iter_mut().enumerate() {
                    let dy = mean_t[row] - mean_o[2];
                    eq_row[0] += dx0 * dx0;
                    eq_row[1] += dx0 * dx1;
                    eq_row[2] += dx1 * dx1;
                    eq_row[3] += dx0 * dy;
                    eq_row[4] += dx1 * dy;
                }
                kept += 1;
            }
        }
        println!("{stem}: {kept} blocks");
        total_blocks += kept;
    }

    println!("total kept blocks: {total_blocks}");
    println!("M (rows sum to 1):");
    println!("[");
    for eq_row in &eq {
        let [a00, a01, a11, b0, b1] = *eq_row;
        let det = a00 * a11 - a01 * a01;
        if det.abs() < 1e-18 {
            return Err("singular normal equations".into());
        }
        let m0 = (b0 * a11 - b1 * a01) / det;
        let m1 = (a00 * b1 - a01 * b0) / det;
        let m2 = 1.0 - m0 - m1;
        println!("    [{m0:.5}, {m1:.5}, {m2:.5}],");
    }
    println!("]");
    Ok(())
}
