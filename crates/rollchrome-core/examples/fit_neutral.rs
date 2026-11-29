//! Measuring tool for a camera's neutral calibration (`media::develop::neutral`).
//!
//! Develops RAW files through Develop's own neutral path (`develop_for_edit_with`) at a grid of
//! exposure, highlight-lift and taper values, so the result can be compared with a reference
//! rendering of the same files — Apple's, from `sips` — and the values that match chosen.
//!
//! cargo run --release -p rollchrome-core --example fit_neutral -- [--colour none] [--long-edge <px>] <out dir> <ev,ev,...> <hl,hl,...> <start,start,...> <end,end,...> <raw files...>
//!
//! `--long-edge <px>` downscales each developed image to that long edge before writing the JPEG
//! (useful with `measure_neutral.py`, which resizes to 1920x1280). Writes
//! `<out dir>/<ev>_<hl>_<start>_<end>/<stem>.jpg` and prints each file's camera make and model and
//! its current calibration.

use image::imageops::FilterType;
use rollchrome_core::media::develop::neutral::{
    apply_neutral, calibration_for, NeutralCalibration, Taper,
};
use rollchrome_core::media::develop::{
    linear_to_developed_with, output_sharpen, prophoto_to_srgb16, ToneCurve,
};
use rollchrome_core::tools::develop::develop_neutral_linear;
use std::path::Path;

fn parse_f32_list(s: &str) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    s.split(',')
        .map(|v| v.trim().parse::<f32>().map_err(Into::into))
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut colour_none = false;
    let mut long_edge: Option<u32> = None;
    let mut args = Vec::with_capacity(raw_args.len());
    let mut i = 0;
    while i < raw_args.len() {
        if raw_args[i] == "--colour" {
            let val = raw_args
                .get(i + 1)
                .ok_or("--colour requires an argument (e.g. none)")?;
            if val != "none" {
                return Err(format!("unsupported --colour value: {val} (only `none`)").into());
            }
            colour_none = true;
            i += 2;
        } else if raw_args[i] == "--long-edge" {
            let val = raw_args
                .get(i + 1)
                .ok_or("--long-edge requires a pixel size")?;
            long_edge = Some(val.parse::<u32>()?);
            i += 2;
        } else {
            args.push(raw_args[i].clone());
            i += 1;
        }
    }
    if args.len() < 6 {
        eprintln!(
            "usage: fit_neutral [--colour none] [--long-edge <px>] <out dir> <ev,ev,...> <hl,hl,...> <start,start,...> <end,end,...> <raw files...>"
        );
        std::process::exit(2);
    }
    let out = Path::new(&args[0]);
    let evs = parse_f32_list(&args[1])?;
    let hls = parse_f32_list(&args[2])?;
    let starts = parse_f32_list(&args[3])?;
    let ends = parse_f32_list(&args[4])?;

    for file in &args[5..] {
        let path = Path::new(file);
        let raw = std::fs::read(path)?;
        let current = match rollchrome_core::media::lens::lens_info(&raw) {
            Some(info) => {
                let cal = calibration_for(&info.make, &info.model);
                println!(
                    "{}: make {:?}, model {:?}, current calibration {:?}",
                    path.display(),
                    info.make,
                    info.model,
                    cal
                );
                cal
            }
            None => {
                println!("{}: camera not identified", path.display());
                NeutralCalibration::default()
            }
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("a file without a name")?;
        let (linear, _warnings) = develop_neutral_linear(&raw)?;
        let colour = if colour_none { None } else { current.colour };
        for ev in &evs {
            for hl in &hls {
                for start in &starts {
                    for end in &ends {
                        if start >= end {
                            continue;
                        }
                        let cal = NeutralCalibration {
                            exposure_ev: *ev,
                            colour,
                            highlight_ev: *hl,
                            taper: Some(Taper {
                                start: *start,
                                end: *end,
                            }),
                        };
                        let mut pixels = linear.pixels.clone();
                        apply_neutral(&mut pixels, &cal);
                        let mut developed = linear_to_developed_with(
                            linear.width,
                            linear.height,
                            &pixels,
                            linear.orientation,
                            linear.demosaic,
                            ToneCurve::Standard,
                        )?;
                        output_sharpen(&mut developed.image);
                        let img16 = prophoto_to_srgb16(&developed);
                        let (w, h) = img16.dimensions();
                        let img8 = image::RgbImage::from_fn(w, h, |x, y| {
                            let p = img16.get_pixel(x, y);
                            image::Rgb([(p[0] >> 8) as u8, (p[1] >> 8) as u8, (p[2] >> 8) as u8])
                        });
                        let img8 = if let Some(edge) = long_edge {
                            let max_dim = w.max(h);
                            if max_dim > edge && edge > 0 {
                                let nw = (w as u64 * edge as u64 / max_dim as u64).max(1) as u32;
                                let nh = (h as u64 * edge as u64 / max_dim as u64).max(1) as u32;
                                image::imageops::resize(&img8, nw, nh, FilterType::Lanczos3)
                            } else {
                                img8
                            }
                        } else {
                            img8
                        };
                        let dir = out.join(format!("{ev:+.2}_{hl:+.2}_{start:.3}_{end:.3}"));
                        std::fs::create_dir_all(&dir)?;
                        img8.save(dir.join(format!("{stem}.jpg")))?;
                    }
                }
            }
        }
    }
    Ok(())
}
