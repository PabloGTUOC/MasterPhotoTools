//! Renders P1100528 and P1100560 on every stock in `FILM_STOCKS` via `render_stock`,
//! writes one contact sheet per group under `<out dir>`, and verifies byte-for-byte parity:
//! - the 13 kept stocks match `render_film` on P1100528,
//! - `kodak_vision3_250d` matches `render_film_ql` with Qlick Lab's 0.3.4 profile on P1100528.
//!
//! Usage:
//!   cargo run --release -p rollchrome-core --features film,film-ql --example film_stock_sheet -- \
//!       target/ql1b ~/Desktop/Revelar/IN/P1100528.RW2 ~/Desktop/Revelar/IN/P1100560.RW2

use fast_image_resize as fr;
use image::{DynamicImage, GenericImage, ImageBuffer, Rgb, RgbImage};
use phototools_core::media::jpeg::{encode, JpegOptions};
use rollchrome_core::media::develop::{
    downscaled_size, linear_to_developed_with, prophoto_to_srgb16, Demosaic, LinearProPhoto,
    ToneCurve,
};
use rollchrome_core::media::edit::lut::Lut;
use rollchrome_core::media::film::{
    edit_film_lut, ensure_film_data_ql, render_film, render_film_ql, render_stock, FilmBackend,
    FilmEngine, FilmGroup, FilmOutput, Grain, FILM_STOCKS,
};
use rollchrome_core::tools::develop::develop_neutral_linear;
use std::path::{Path, PathBuf};
use std::time::Instant;

const QL_VISION3_250D_034: &[u8] =
    include_bytes!("../tests/fixtures/qlick_lab_kodak_vision3_250d.json");

struct Decoded {
    stem: String,
    orientation: u16,
    width: u32,
    height: u32,
    pixels: Vec<[f32; 3]>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let mut make_luts = false;
    let mut measure_edit_ev = false;
    let mut positional: Vec<String> = Vec::new();
    for a in &args[1..] {
        match a.as_str() {
            "--luts" => make_luts = true,
            "--measure-edit-ev" => measure_edit_ev = true,
            _ => positional.push(a.clone()),
        }
    }
    if positional.len() != 3 {
        eprintln!("usage: film_stock_sheet [--luts] [--measure-edit-ev] <out dir> <raw1> <raw2>");
        std::process::exit(2);
    }
    let out_dir = PathBuf::from(&positional[0]);
    std::fs::create_dir_all(&out_dir)?;
    let data_dir = out_dir.join("_film_data");

    if make_luts {
        let luts_dir = out_dir.join("luts");
        std::fs::create_dir_all(&luts_dir)?;
        let t_luts = Instant::now();
        let ql_stocks: Vec<_> = FILM_STOCKS
            .iter()
            .filter(|s| s.engine == FilmEngine::QlickLab)
            .collect();
        for stock in &ql_stocks {
            let lut = edit_film_lut(stock.id, &data_dir)?;
            std::fs::write(luts_dir.join(&lut.file_name), &lut.cube)?;
        }
        let elapsed = t_luts.elapsed().as_secs_f64();
        println!(
            "luts: {} Qlick-engine Edit LUTs -> {} in {:.2}s ({:.2}s/LUT)",
            ql_stocks.len(),
            luts_dir.display(),
            elapsed,
            elapsed / ql_stocks.len().max(1) as f64
        );
        if !measure_edit_ev {
            return Ok(());
        }
    }

    let t_total = Instant::now();
    let mut sources = Vec::new();
    for raw_arg in [&positional[1], &positional[2]] {
        let p = Path::new(raw_arg);
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("bad stem")?
            .to_string();
        let raw = std::fs::read(p)?;
        let (lin, _) = develop_neutral_linear(&raw)?;
        let (width, height, pixels) = downscale_linear(&lin, 1920)?;
        sources.push(Decoded {
            stem,
            orientation: lin.orientation,
            width,
            height,
            pixels,
        });
    }

    if measure_edit_ev {
        let ev_stocks = [
            "kodak_vision3_250d",
            "kodak_portra_800_push1",
            "fujifilm_velvia_50",
        ];
        let mut stock_means = Vec::new();
        for stock in ev_stocks {
            let lut_data = edit_film_lut(stock, &data_dir)?;
            let lut = Lut::from_bytes(&lut_data.file_name, lut_data.cube.as_bytes())?;
            let mut ev_sum = 0.0f64;
            let mut ev_cnt = 0u64;
            for src in &sources {
                let rendered = render_stock(
                    &src.pixels,
                    src.width,
                    src.height,
                    stock,
                    Grain::Off,
                    0.0,
                    false,
                    FilmOutput::Srgb,
                    FilmBackend::Auto,
                    &data_dir,
                )?;
                let dev = linear_to_developed_with(
                    src.width,
                    src.height,
                    &src.pixels,
                    src.orientation,
                    Demosaic::Bayer,
                    ToneCurve::Standard,
                )?;
                let neutral16 = prophoto_to_srgb16(&dev);
                let neutral_px: Vec<[f32; 3]> = neutral16
                    .as_raw()
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|c| {
                        [
                            f32::from(c[0]) / 65535.0,
                            f32::from(c[1]) / 65535.0,
                            f32::from(c[2]) / 65535.0,
                        ]
                    })
                    .collect();
                for (r_px, n_px) in rendered.iter().zip(neutral_px.iter()) {
                    let l_px = lut.sample(*n_px);
                    let lr = 0.2126 * srgb_to_lin(f64::from(r_px[0].clamp(0.0, 1.0)))
                        + 0.7152 * srgb_to_lin(f64::from(r_px[1].clamp(0.0, 1.0)))
                        + 0.0722 * srgb_to_lin(f64::from(r_px[2].clamp(0.0, 1.0)));
                    let ll = 0.2126 * srgb_to_lin(f64::from(l_px[0].clamp(0.0, 1.0)))
                        + 0.7152 * srgb_to_lin(f64::from(l_px[1].clamp(0.0, 1.0)))
                        + 0.0722 * srgb_to_lin(f64::from(l_px[2].clamp(0.0, 1.0)));
                    if lr > 0.01 && ll > 0.01 {
                        ev_sum += (ll / lr).log2();
                        ev_cnt += 1;
                    }
                }
            }
            let mean_ev = if ev_cnt > 0 {
                ev_sum / ev_cnt as f64
            } else {
                0.0
            };
            println!("edit-ev {stock}: mean (LUT - render_stock) = {mean_ev:+.4} EV");
            stock_means.push(mean_ev);
        }
        let overall = stock_means.iter().sum::<f64>() / stock_means.len() as f64;
        println!("edit-ev overall mean = {overall:+.4} EV");
        return Ok(());
    }

    let groups = [
        (
            FilmGroup::ColourNegative,
            "colour_negative.jpg",
            "Colour negative",
        ),
        (FilmGroup::Slide, "slide.jpg", "Slide"),
        (
            FilmGroup::MotionPicture,
            "motion_picture.jpg",
            "Motion picture",
        ),
        (
            FilmGroup::BlackAndWhite,
            "black_and_white.jpg",
            "Black and white",
        ),
    ];

    let mut kept_verified = 0usize;
    for (group, file_name, group_title) in groups {
        let stocks: Vec<_> = FILM_STOCKS.iter().filter(|s| s.group == group).collect();
        let mut tiles: Vec<(String, RgbImage, RgbImage)> = Vec::with_capacity(stocks.len());
        for stock in &stocks {
            let out0 = render_stock(
                &sources[0].pixels,
                sources[0].width,
                sources[0].height,
                stock.id,
                Grain::Off,
                0.0,
                false,
                FilmOutput::Srgb,
                FilmBackend::Auto,
                &data_dir,
            )?;
            let out1 = render_stock(
                &sources[1].pixels,
                sources[1].width,
                sources[1].height,
                stock.id,
                Grain::Off,
                0.0,
                false,
                FilmOutput::Srgb,
                FilmBackend::Auto,
                &data_dir,
            )?;

            if stock.engine == FilmEngine::Rollchrome {
                let ref0 = render_film(
                    &sources[0].pixels,
                    sources[0].width,
                    sources[0].height,
                    stock.id,
                    Grain::Off,
                    0.0,
                    FilmOutput::Srgb,
                    FilmBackend::Auto,
                    &data_dir,
                )?;
                if out0 != ref0 {
                    return Err(format!("kept stock {} differs from render_film!", stock.id).into());
                }
                kept_verified += 1;
            }

            if stock.id == "kodak_vision3_250d" {
                let base = ensure_film_data_ql(&data_dir)?;
                let ql_034_dir = out_dir.join("_ql_034_check");
                copy_dir_recursive(&base, &ql_034_dir)?;
                std::fs::write(
                    ql_034_dir.join("profiles/kodak_vision3_250d.json"),
                    QL_VISION3_250D_034,
                )?;
                let ref_ql = render_film_ql(
                    &sources[0].pixels,
                    sources[0].width,
                    sources[0].height,
                    "kodak_vision3_250d",
                    Grain::Off,
                    0.0,
                    FilmOutput::Srgb,
                    FilmBackend::Auto,
                    &ql_034_dir,
                )?;
                if out0 != ref_ql {
                    return Err(
                        "kodak_vision3_250d render_stock differs from render_film_ql!".into(),
                    );
                }
                println!("verified: kodak_vision3_250d matches Qlick Lab 0.3.4 render_film_ql byte-for-byte");
            }

            let img0 = to_upright(
                &srgb_f32_to_rgb8(&out0, sources[0].width, sources[0].height)?,
                u32::from(sources[0].orientation),
            );
            let img1 = to_upright(
                &srgb_f32_to_rgb8(&out1, sources[1].width, sources[1].height)?,
                u32::from(sources[1].orientation),
            );
            tiles.push((
                stock.name.to_string(),
                fit_width(&img0, 320)?,
                fit_width(&img1, 320)?,
            ));
        }

        let sheet_path = out_dir.join(file_name);
        build_group_sheet(
            &sheet_path,
            group_title,
            &sources[0].stem,
            &sources[1].stem,
            &tiles,
        )?;
        println!(
            "{}: {} stocks -> {}",
            group_title,
            stocks.len(),
            sheet_path.display()
        );
    }

    println!(
        "verified: {kept_verified} kept stocks match render_film byte-for-byte; total elapsed: {:.2}s",
        t_total.elapsed().as_secs_f64()
    );
    Ok(())
}

fn build_group_sheet(
    path: &Path,
    title: &str,
    stem0: &str,
    stem1: &str,
    tiles: &[(String, RgbImage, RgbImage)],
) -> Result<(), Box<dyn std::error::Error>> {
    let pad = 16u32;
    let gap = 8u32;
    let title_h = 28u32;
    let label_h = 24u32;
    let tile_w = 320u32;
    let pair_w = tile_w * 2 + gap;
    let pairs_per_row = 3u32;
    let rows = (tiles.len() as u32).div_ceil(pairs_per_row);
    let max_h = tiles
        .iter()
        .map(|(_, a, b)| a.height().max(b.height()))
        .max()
        .unwrap_or(240);

    let total_w = pad + pairs_per_row * (pair_w + pad);
    let total_h = pad + title_h + rows * (max_h + label_h + pad);
    let mut sheet = ImageBuffer::from_pixel(total_w, total_h, Rgb([18, 18, 22]));
    draw_label(
        &mut sheet,
        pad,
        pad,
        &format!("{title} ({} stocks: {stem0} | {stem1})", tiles.len()),
    );

    for (idx, (name, img0, img1)) in tiles.iter().enumerate() {
        let r = idx as u32 / pairs_per_row;
        let c = idx as u32 % pairs_per_row;
        let x = pad + c * (pair_w + pad);
        let y = pad + title_h + r * (max_h + label_h + pad);
        let _ = sheet.copy_from(img0, x, y);
        let _ = sheet.copy_from(img1, x + tile_w + gap, y);
        draw_label(&mut sheet, x, y + max_h + 6, name);
    }

    let bytes = encode(
        &DynamicImage::ImageRgb8(sheet),
        &JpegOptions::deliverable(92),
    )?;
    std::fs::write(path, bytes)?;
    Ok(())
}

fn downscale_linear(
    lin: &LinearProPhoto,
    long_edge: u32,
) -> Result<(u32, u32, Vec<[f32; 3]>), String> {
    let (nw, nh) = downscaled_size(lin.width, lin.height, long_edge);
    if (nw, nh) == (lin.width, lin.height) {
        return Ok((lin.width, lin.height, lin.pixels.clone()));
    }
    let flat: Vec<u8> = lin
        .pixels
        .iter()
        .flat_map(|p| {
            p[0].to_ne_bytes()
                .into_iter()
                .chain(p[1].to_ne_bytes())
                .chain(p[2].to_ne_bytes())
        })
        .collect();
    let src = fr::images::Image::from_vec_u8(lin.width, lin.height, flat, fr::PixelType::F32x3)
        .map_err(|e| format!("fr src: {e}"))?;
    let mut dst = fr::images::Image::new(nw, nh, fr::PixelType::F32x3);
    let mut resizer = fr::Resizer::new();
    resizer
        .resize(
            &src,
            &mut dst,
            &fr::ResizeOptions::new()
                .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::CatmullRom)),
        )
        .map_err(|e| format!("fr resize: {e}"))?;
    let bytes = dst.into_vec();
    let pixels: Vec<[f32; 3]> = bytes
        .as_chunks::<12>()
        .0
        .iter()
        .map(|c| {
            [
                f32::from_ne_bytes([c[0], c[1], c[2], c[3]]),
                f32::from_ne_bytes([c[4], c[5], c[6], c[7]]),
                f32::from_ne_bytes([c[8], c[9], c[10], c[11]]),
            ]
        })
        .collect();
    Ok((nw, nh, pixels))
}

fn srgb_to_lin(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_f32_to_rgb8(pixels: &[[f32; 3]], width: u32, height: u32) -> Result<RgbImage, String> {
    let mut buf = Vec::with_capacity((width * height * 3) as usize);
    for px in pixels {
        buf.push((px[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        buf.push((px[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        buf.push((px[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    }
    RgbImage::from_raw(width, height, buf).ok_or_else(|| "bad rgb8 buffer".to_string())
}

fn fit_width(img: &RgbImage, target_w: u32) -> Result<RgbImage, String> {
    let target_h = ((img.height() as f64 / img.width() as f64) * target_w as f64).round() as u32;
    let src = fr::images::Image::from_vec_u8(
        img.width(),
        img.height(),
        img.as_raw().clone(),
        fr::PixelType::U8x3,
    )
    .map_err(|e| format!("fr src: {e}"))?;
    let mut dst = fr::images::Image::new(target_w, target_h, fr::PixelType::U8x3);
    let mut resizer = fr::Resizer::new();
    resizer
        .resize(
            &src,
            &mut dst,
            &fr::ResizeOptions::new()
                .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3)),
        )
        .map_err(|e| format!("fr resize: {e}"))?;
    RgbImage::from_raw(target_w, target_h, dst.into_vec()).ok_or_else(|| "bad resized".to_string())
}

fn to_upright(img: &RgbImage, orientation: u32) -> RgbImage {
    match orientation {
        2 => image::imageops::flip_horizontal(img),
        3 => image::imageops::rotate180(img),
        4 => image::imageops::flip_vertical(img),
        5 => image::imageops::flip_horizontal(&image::imageops::rotate90(img)),
        6 => image::imageops::rotate90(img),
        7 => image::imageops::flip_horizontal(&image::imageops::rotate270(img)),
        8 => image::imageops::rotate270(img),
        _ => img.clone(),
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

fn draw_label(img: &mut RgbImage, x0: u32, y0: u32, text: &str) {
    for (ci, ch) in text.bytes().enumerate() {
        let cx = x0 + (ci as u32) * 8;
        if cx + 6 >= img.width() {
            break;
        }
        let glyph = match ch {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'_'
            | b'-'
            | b'.'
            | b':'
            | b'('
            | b')'
            | b'/'
            | b','
            | b'|' => glyph_5x7(ch.to_ascii_uppercase()),
            _ => [0u8; 7],
        };
        for (row, bits) in glyph.iter().enumerate() {
            let py = y0 + row as u32 * 2;
            if py + 1 >= img.height() {
                break;
            }
            for col in 0..5u32 {
                if (bits >> (4 - col)) & 1 == 1 {
                    let px = cx + col;
                    img.put_pixel(px, py, Rgb([235, 235, 240]));
                    img.put_pixel(px, py + 1, Rgb([235, 235, 240]));
                }
            }
        }
    }
}

fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        b'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        b'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        b'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        b'0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        b'1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        b'3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        b'4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        b'5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        b'6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        b'7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        b'9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        b'-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        b':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        b'/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        b',' => [0x00, 0x00, 0x00, 0x00, 0x06, 0x04, 0x08],
        b'|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        _ => [0u8; 7],
    }
}
