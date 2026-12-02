//! Measures Rollchrome's pinned `spektrafilm-rs` (`render_film`) against Qlick Lab's fork
//! (`render_film_ql`) across the 13 kept film stocks, plus a smoke render of Qlick Lab's
//! 0.3.4 `kodak_vision3_250d` profile through `render_film_ql`.
//!
//! Usage:
//!   cargo run --release -p rollchrome-core --features film,film-ql --example film_engines -- \
//!       <out dir> [--long-edge 1920] [--stocks s1,s2,...] <raw files...>

use fast_image_resize as fr;
use image::{DynamicImage, GenericImage, ImageBuffer, Rgb, RgbImage};
use phototools_core::media::jpeg::{encode, JpegOptions};
use rayon::prelude::*;
use rollchrome_core::media::develop::{downscaled_size, LinearProPhoto};
use rollchrome_core::media::film::{
    ensure_film_data, render_film, render_film_ql, render_film_ql_matched, FilmBackend, FilmOutput,
    Grain,
};
use rollchrome_core::tools::develop::develop_neutral_linear;
use std::path::{Path, PathBuf};
use std::time::Instant;

const KEPT_STOCKS: [&str; 13] = [
    "fujifilm_c200",
    "fujifilm_pro_400h",
    "fujifilm_provia_100f",
    "fujifilm_velvia_100",
    "fujifilm_xtra_400",
    "kodak_ektachrome_100",
    "kodak_ektar_100",
    "kodak_gold_200",
    "kodak_kodachrome_64",
    "kodak_portra_160",
    "kodak_portra_400",
    "kodak_portra_800",
    "kodak_ultramax_400",
];

const SHEET_STEMS: [&str; 4] = ["P1100528", "P1100556", "P1100560", "P1100606"];

const QL_VISION3_250D_034: &[u8] =
    include_bytes!("../tests/fixtures/qlick_lab_kodak_vision3_250d.json");

struct DecodedSource {
    stem: String,
    orientation: u16,
    width: u32,
    height: u32,
    pixels: Vec<[f32; 3]>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: film_engines <out dir> [--long-edge 1920] [--stocks a,b] <raw files...>");
        std::process::exit(2);
    }

    let out_dir = PathBuf::from(&args[1]);
    let mut long_edge = 1920u32;
    let mut selected_stocks: Option<Vec<String>> = None;
    let mut raw_paths: Vec<PathBuf> = Vec::new();

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--long-edge" => {
                i += 1;
                if i >= args.len() {
                    return Err("--long-edge requires a value".into());
                }
                long_edge = args[i].parse()?;
            }
            "--stocks" => {
                i += 1;
                if i >= args.len() {
                    return Err("--stocks requires a comma-separated list".into());
                }
                selected_stocks = Some(
                    args[i]
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
            other => raw_paths.push(PathBuf::from(other)),
        }
        i += 1;
    }

    if raw_paths.is_empty() {
        return Err("no raw files given".into());
    }

    let stocks: Vec<String> =
        selected_stocks.unwrap_or_else(|| KEPT_STOCKS.iter().map(|s| (*s).to_string()).collect());

    std::fs::create_dir_all(out_dir.join("sheets"))?;
    let film_data_dir = out_dir.join("_film_data");
    let unpacked_data = ensure_film_data(&film_data_dir)?;

    let t_total = Instant::now();
    let t_src = Instant::now();
    let mut sources: Vec<DecodedSource> = raw_paths
        .par_iter()
        .map(|path| -> Result<DecodedSource, String> {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| format!("bad stem: {}", path.display()))?
                .to_string();
            let raw = std::fs::read(path).map_err(|e| format!("{stem}: {e}"))?;
            let (lin, _) = develop_neutral_linear(&raw).map_err(|e| format!("{stem}: {e}"))?;
            let (w, h, pixels) = downscale_linear(&lin, long_edge)?;
            Ok(DecodedSource {
                stem,
                orientation: lin.orientation,
                width: w,
                height: h,
                pixels,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    sources.sort_by(|a, b| a.stem.cmp(&b.stem));
    println!(
        "decoded {} RAWs to {} px long edge in {:.2}s",
        sources.len(),
        long_edge,
        t_src.elapsed().as_secs_f64()
    );

    println!(
        "\nTable 1: today <-> Qlick defaults\n{:<24} {:>7} {:>7} {:>7} {:>7} {:>8} {:>10} {:>10}",
        "stock", "time_s", "dR/255", "dG/255", "dB/255", "ev_ql-td", "chr_ql/td", "same_pic"
    );

    let mut matched_rows: Vec<(String, f64, DiffSummary)> = Vec::with_capacity(stocks.len());

    for stock in &stocks {
        let t_stock = Instant::now();
        let stock_dir = out_dir.join(stock);
        std::fs::create_dir_all(&stock_dir)?;

        let mut results: Vec<(String, u16, RgbImage, RgbImage, RgbImage)> =
            Vec::with_capacity(sources.len());
        let mut acc_def = DiffAccum::default();
        let mut acc_mat = DiffAccum::default();

        for src in &sources {
            let out_today = render_film(
                &src.pixels,
                src.width,
                src.height,
                stock,
                Grain::Off,
                0.0,
                FilmOutput::Srgb,
                FilmBackend::Auto,
                &film_data_dir,
            )
            .map_err(|e| format!("{stock} {} today: {e}", src.stem))?;

            let out_qlick = render_film_ql(
                &src.pixels,
                src.width,
                src.height,
                stock,
                Grain::Off,
                0.0,
                FilmOutput::Srgb,
                FilmBackend::Auto,
                &unpacked_data,
            )
            .map_err(|e| format!("{stock} {} qlick: {e}", src.stem))?;

            let out_matched = render_film_ql_matched(
                &src.pixels,
                src.width,
                src.height,
                stock,
                Grain::Off,
                0.0,
                FilmOutput::Srgb,
                FilmBackend::Auto,
                &unpacked_data,
            )
            .map_err(|e| format!("{stock} {} qlick_matched: {e}", src.stem))?;

            acc_def.push_pair(&out_today, &out_qlick);
            acc_mat.push_pair(&out_today, &out_matched);

            let img_today = srgb_f32_to_rgb8(&out_today, src.width, src.height)?;
            let img_qlick = srgb_f32_to_rgb8(&out_qlick, src.width, src.height)?;
            let img_matched = srgb_f32_to_rgb8(&out_matched, src.width, src.height)?;

            let jpeg_today = encode(
                &DynamicImage::ImageRgb8(img_today.clone()),
                &JpegOptions::deliverable(95),
            )?;
            let jpeg_qlick = encode(
                &DynamicImage::ImageRgb8(img_qlick.clone()),
                &JpegOptions::deliverable(95),
            )?;
            let jpeg_matched = encode(
                &DynamicImage::ImageRgb8(img_matched.clone()),
                &JpegOptions::deliverable(95),
            )?;

            std::fs::write(
                stock_dir.join(format!("{}_today.jpg", src.stem)),
                jpeg_today,
            )?;
            std::fs::write(
                stock_dir.join(format!("{}_qlick.jpg", src.stem)),
                jpeg_qlick,
            )?;
            std::fs::write(
                stock_dir.join(format!("{}_qlick_matched.jpg", src.stem)),
                jpeg_matched,
            )?;

            results.push((
                src.stem.clone(),
                src.orientation,
                img_today,
                img_qlick,
                img_matched,
            ));
        }

        build_sheet(
            &out_dir.join("sheets").join(format!("{stock}.jpg")),
            stock,
            &results,
        )?;

        let elapsed = t_stock.elapsed().as_secs_f64();
        let s_def = acc_def.finish();
        let s_mat = acc_mat.finish();
        println!(
            "{:<24} {:>6.2}s {:>7.3} {:>7.3} {:>7.3} {:>+8.4} {:>10.4} {:>10}",
            stock,
            elapsed,
            s_def.dr,
            s_def.dg,
            s_def.db,
            s_def.ev,
            s_def.chr,
            if s_def.same_pic { "yes" } else { "no" }
        );
        matched_rows.push((stock.clone(), elapsed, s_mat));
    }

    println!(
        "\nTable 2: today <-> Qlick matched\n{:<24} {:>7} {:>7} {:>7} {:>7} {:>8} {:>10} {:>10}",
        "stock", "time_s", "dR/255", "dG/255", "dB/255", "ev_qm-td", "chr_qm/td", "same_pic"
    );
    for (stock, elapsed, s) in &matched_rows {
        println!(
            "{:<24} {:>6.2}s {:>7.3} {:>7.3} {:>7.3} {:>+8.4} {:>10.4} {:>10}",
            stock,
            elapsed,
            s.dr,
            s.dg,
            s.db,
            s.ev,
            s.chr,
            if s.same_pic { "yes" } else { "no" }
        );
    }

    // Smoke render Kodak Vision3 250D with Qlick Lab's 0.3.4 profile through `render_film_ql`.
    if let Some(first) = sources.first() {
        let t_v3 = Instant::now();
        let ql_034_dir = out_dir.join("_film_data_ql_034");
        copy_dir_recursive(&unpacked_data, &ql_034_dir)?;
        std::fs::write(
            ql_034_dir.join("profiles/kodak_vision3_250d.json"),
            QL_VISION3_250D_034,
        )?;
        let out_v3 = render_film_ql(
            &first.pixels,
            first.width,
            first.height,
            "kodak_vision3_250d",
            Grain::Off,
            0.0,
            FilmOutput::Srgb,
            FilmBackend::Auto,
            &ql_034_dir,
        )?;
        let img_v3 = srgb_f32_to_rgb8(&out_v3, first.width, first.height)?;
        let upright_v3 = to_upright(&img_v3, u32::from(first.orientation));
        let v3_dir = out_dir.join("vision3_250d_ql_034");
        std::fs::create_dir_all(&v3_dir)?;
        let v3_path = v3_dir.join(format!("{}_qlick_034.jpg", first.stem));
        let v3_bytes = encode(
            &DynamicImage::ImageRgb8(upright_v3),
            &JpegOptions::deliverable(95),
        )?;
        std::fs::write(&v3_path, v3_bytes)?;
        println!(
            "\nV3 250D (Qlick Lab 0.3.4 profile) -> {} ({:.2}s)",
            v3_path.display(),
            t_v3.elapsed().as_secs_f64()
        );
    }

    println!("total elapsed: {:.2}s", t_total.elapsed().as_secs_f64());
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

fn srgb_f32_to_rgb8(pixels: &[[f32; 3]], width: u32, height: u32) -> Result<RgbImage, String> {
    let mut buf = Vec::with_capacity((width * height * 3) as usize);
    for px in pixels {
        buf.push((px[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        buf.push((px[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        buf.push((px[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    }
    RgbImage::from_raw(width, height, buf).ok_or_else(|| "bad rgb8 buffer".to_string())
}

#[derive(Default)]
struct DiffAccum {
    dr_sum: f64,
    dg_sum: f64,
    db_sum: f64,
    ev_sum: f64,
    ev_cnt: u64,
    c_td_sum: f64,
    c_ql_sum: f64,
    px_cnt: u64,
}

struct DiffSummary {
    dr: f64,
    dg: f64,
    db: f64,
    ev: f64,
    chr: f64,
    same_pic: bool,
}

impl DiffAccum {
    fn push_pair(&mut self, today: &[[f32; 3]], other: &[[f32; 3]]) {
        for (pt, pq) in today.iter().zip(other.iter()) {
            let r_t = f64::from(pt[0].clamp(0.0, 1.0));
            let g_t = f64::from(pt[1].clamp(0.0, 1.0));
            let b_t = f64::from(pt[2].clamp(0.0, 1.0));
            let r_q = f64::from(pq[0].clamp(0.0, 1.0));
            let g_q = f64::from(pq[1].clamp(0.0, 1.0));
            let b_q = f64::from(pq[2].clamp(0.0, 1.0));

            self.dr_sum += (r_q - r_t).abs() * 255.0;
            self.dg_sum += (g_q - g_t).abs() * 255.0;
            self.db_sum += (b_q - b_t).abs() * 255.0;

            let rl_t = srgb_to_lin(r_t);
            let gl_t = srgb_to_lin(g_t);
            let bl_t = srgb_to_lin(b_t);
            let rl_q = srgb_to_lin(r_q);
            let gl_q = srgb_to_lin(g_q);
            let bl_q = srgb_to_lin(b_q);

            let l_t = 0.2126 * rl_t + 0.7152 * gl_t + 0.0722 * bl_t;
            let l_q = 0.2126 * rl_q + 0.7152 * gl_q + 0.0722 * bl_q;
            if l_t > 0.01 && l_q > 0.01 {
                self.ev_sum += (l_q / l_t).log2();
                self.ev_cnt += 1;
            }
            self.c_td_sum += rl_t.max(gl_t).max(bl_t) - rl_t.min(gl_t).min(bl_t);
            self.c_ql_sum += rl_q.max(gl_q).max(bl_q) - rl_q.min(gl_q).min(bl_q);
            self.px_cnt += 1;
        }
    }

    fn finish(&self) -> DiffSummary {
        let n = self.px_cnt.max(1) as f64;
        let dr = self.dr_sum / n;
        let dg = self.dg_sum / n;
        let db = self.db_sum / n;
        let ev = if self.ev_cnt > 0 {
            self.ev_sum / self.ev_cnt as f64
        } else {
            0.0
        };
        let chr = if self.c_td_sum > 0.0 {
            self.c_ql_sum / self.c_td_sum
        } else {
            1.0
        };
        let same_pic = dr <= 1.0 && dg <= 1.0 && db <= 1.0 && ev.abs() <= 0.01;
        DiffSummary {
            dr,
            dg,
            db,
            ev,
            chr,
            same_pic,
        }
    }
}

fn build_sheet(
    path: &Path,
    stock: &str,
    results: &[(String, u16, RgbImage, RgbImage, RgbImage)],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut cols: Vec<(&str, RgbImage, RgbImage, RgbImage)> = Vec::new();
    for stem in SHEET_STEMS {
        if let Some((_, ori, today, qlick, matched)) =
            results.iter().find(|(st, _, _, _, _)| st == stem)
        {
            let ut = to_upright(today, u32::from(*ori));
            let uq = to_upright(qlick, u32::from(*ori));
            let um = to_upright(matched, u32::from(*ori));
            cols.push((
                stem,
                fit_width(&ut, 480)?,
                fit_width(&uq, 480)?,
                fit_width(&um, 480)?,
            ));
        }
    }
    if cols.is_empty() {
        return Ok(());
    }
    let pad = 16u32;
    let title_h = 26u32;
    let label_h = 24u32;
    let col_w = 480u32;
    let max_h = cols
        .iter()
        .map(|(_, a, b, c)| a.height().max(b.height()).max(c.height()))
        .max()
        .unwrap_or(320);
    let total_w = pad + cols.len() as u32 * (col_w + pad);
    let total_h = pad + title_h + 3 * (label_h + max_h + pad);
    let mut sheet = ImageBuffer::from_pixel(total_w, total_h, Rgb([18, 18, 22]));
    draw_label(&mut sheet, pad, pad, stock);
    let y_a_lbl = pad + title_h;
    for (idx, (stem, today, qlick, matched)) in cols.iter().enumerate() {
        let x = pad + idx as u32 * (col_w + pad);
        draw_label(&mut sheet, x, y_a_lbl, &format!("{stem} (TODAY)"));
        let _ = sheet.copy_from(today, x, y_a_lbl + label_h);
        let y_b = y_a_lbl + label_h + max_h + pad;
        draw_label(&mut sheet, x, y_b, &format!("{stem} (QLICK)"));
        let _ = sheet.copy_from(qlick, x, y_b + label_h);
        let y_c = y_b + label_h + max_h + pad;
        draw_label(&mut sheet, x, y_c, &format!("{stem} (QLICK MATCHED)"));
        let _ = sheet.copy_from(matched, x, y_c + label_h);
    }
    let sheet_bytes = encode(
        &DynamicImage::ImageRgb8(sheet),
        &JpegOptions::deliverable(92),
    )?;
    std::fs::write(path, sheet_bytes)?;
    Ok(())
}

fn srgb_to_lin(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn fit_width(img: &RgbImage, target_w: u32) -> Result<RgbImage, String> {
    let target_h = ((img.height() as f64 / img.width() as f64) * target_w as f64).round() as u32;
    resize_rgb8(img, target_w, target_h)
}

fn resize_rgb8(img: &RgbImage, target_w: u32, target_h: u32) -> Result<RgbImage, String> {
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
            | b',' => glyph_5x7(ch.to_ascii_uppercase()),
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
        _ => [0u8; 7],
    }
}
