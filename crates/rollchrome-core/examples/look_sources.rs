//! Measures built-in LUT looks and film simulations on two linear sources (AR-3):
//!   A: Rollchrome's own linear development (`develop_neutral_linear`)
//!   B: Apple's scene-referred linear development (`develop_apple_linear`)
//!
//! ```sh
//! cargo run --release -p rollchrome-core --features apple-raw,film --example look_sources -- \
//!     target/ar3 [--long-edge 1920] [--looks id1,id2,...] ~/Desktop/Revelar/IN/*.RW2
//! ```

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use image::{DynamicImage, GenericImage, ImageBuffer, Rgb, RgbImage};
    use phototools_core::media::jpeg::{encode, JpegOptions};
    use rayon::prelude::*;
    use rollchrome_core::media::develop::apple::{develop_apple_linear, AppleOptions};
    use rollchrome_core::media::develop::{
        downscaled_size, linear_to_developed_with, render_sized, LinearProPhoto, OutputFormat,
        ToneCurve,
    };
    use rollchrome_core::media::film::{
        ensure_film_data, render_film, FilmBackend, FilmOutput, Grain, FILM_STOCKS,
    };
    use rollchrome_core::media::looks::builtin::{builtin_look, builtin_look_list};
    use rollchrome_core::media::segment::to_upright;
    use rollchrome_core::tools::develop::develop_neutral_linear;

    let mut args = std::env::args().skip(1);
    let Some(out_arg) = args.next() else {
        eprintln!(
            "usage: look_sources <out dir> [--long-edge N] [--looks id1,id2,...] <raw files...>"
        );
        std::process::exit(2);
    };
    let out_dir = PathBuf::from(out_arg);
    let mut long_edge: u32 = 1920;
    let mut only_looks: Option<HashSet<String>> = None;
    let mut raw_paths: Vec<PathBuf> = Vec::new();

    while let Some(arg) = args.next() {
        if arg == "--long-edge" {
            long_edge = args
                .next()
                .ok_or("--long-edge requires a pixel count")?
                .parse()?;
        } else if let Some(val) = arg.strip_prefix("--long-edge=") {
            long_edge = val.parse()?;
        } else if arg == "--looks" {
            let list = args
                .next()
                .ok_or("--looks requires a comma-separated list")?;
            only_looks = Some(list.split(',').map(|s| s.trim().to_string()).collect());
        } else {
            raw_paths.push(PathBuf::from(arg));
        }
    }

    if raw_paths.is_empty() {
        eprintln!(
            "usage: look_sources <out dir> [--long-edge N] [--looks id1,id2,...] <raw files...>"
        );
        std::process::exit(2);
    }

    std::fs::create_dir_all(out_dir.join("sheets"))?;
    let film_temp = tempfile::tempdir()?;
    let film_data_dir = ensure_film_data(&film_temp.path().join("film"))?;

    struct SourcePair {
        stem: String,
        linear_a: LinearProPhoto,
        linear_b: LinearProPhoto,
        linear_b_matched: LinearProPhoto,
        offset_ev: f64,
    }

    let t_src = Instant::now();
    let mut raw_sources: Vec<(String, LinearProPhoto, LinearProPhoto)> = raw_paths
        .par_iter()
        .map(
            |path| -> Result<(String, LinearProPhoto, LinearProPhoto), String> {
                let stem = Path::new(path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| format!("bad stem: {}", path.display()))?
                    .to_string();
                let raw = std::fs::read(path).map_err(|e| format!("{stem}: {e}"))?;
                let (linear_a, _) =
                    develop_neutral_linear(&raw).map_err(|e| format!("{stem} A: {e}"))?;
                let linear_b = develop_apple_linear(&raw, &AppleOptions::default())
                    .map_err(|e| format!("{stem} B: {e}"))?;
                Ok((stem, linear_a, linear_b))
            },
        )
        .collect::<Result<Vec<_>, _>>()?;
    raw_sources.sort_by(|a, b| a.0.cmp(&b.0));

    // Source difference (Rollchrome linear vs Apple linear) across all files, plus per-file EV match.
    let (mut src_ev_sum, mut src_ev_cnt) = (0.0f64, 0u64);
    let (mut src_ca_sum, mut src_cb_sum, mut src_px_cnt) = (0.0f64, 0.0f64, 0u64);
    let mut sources: Vec<SourcePair> = Vec::with_capacity(raw_sources.len());
    for (stem, linear_a, linear_b) in raw_sources {
        let n = linear_a.pixels.len().min(linear_b.pixels.len());
        let (mut f_ev_sum, mut f_ev_cnt) = (0.0f64, 0u64);
        for (pa, pb) in linear_a.pixels[..n].iter().zip(linear_b.pixels[..n].iter()) {
            let la =
                0.2126 * f64::from(pa[0]) + 0.7152 * f64::from(pa[1]) + 0.0722 * f64::from(pa[2]);
            let lb =
                0.2126 * f64::from(pb[0]) + 0.7152 * f64::from(pb[1]) + 0.0722 * f64::from(pb[2]);
            if la > 0.01 && lb > 0.01 {
                src_ev_sum += (lb / la).log2();
                src_ev_cnt += 1;
                f_ev_sum += (la / lb).log2();
                f_ev_cnt += 1;
            }
            let ca = f64::from(pa[0].max(pa[1]).max(pa[2]) - pa[0].min(pa[1]).min(pa[2]));
            let cb = f64::from(pb[0].max(pb[1]).max(pb[2]) - pb[0].min(pb[1]).min(pb[2]));
            src_ca_sum += ca;
            src_cb_sum += cb;
            src_px_cnt += 1;
        }
        let offset_ev = if f_ev_cnt > 0 {
            f_ev_sum / f_ev_cnt as f64
        } else {
            0.0
        };
        let scale = 2.0f32.powf(offset_ev as f32);
        let matched_pixels = linear_b
            .pixels
            .iter()
            .map(|p| [p[0] * scale, p[1] * scale, p[2] * scale])
            .collect();
        let linear_b_matched = LinearProPhoto {
            width: linear_b.width,
            height: linear_b.height,
            pixels: matched_pixels,
            orientation: linear_b.orientation,
            demosaic: linear_b.demosaic,
        };
        sources.push(SourcePair {
            stem,
            linear_a,
            linear_b,
            linear_b_matched,
            offset_ev,
        });
    }
    let mut offsets: Vec<f64> = sources.iter().map(|s| s.offset_ev).collect();
    offsets.sort_by(|a, b| a.total_cmp(b));
    let off_min = offsets.first().copied().unwrap_or(0.0);
    let off_med = offsets[offsets.len() / 2];
    let off_max = offsets.last().copied().unwrap_or(0.0);
    println!(
        "per-file match offsets (A - B EV): min={:+.3}, median={:+.3}, max={:+.3}",
        off_min, off_med, off_max
    );
    for s in &sources {
        println!("  offset {}: {:+.3} EV", s.stem, s.offset_ev);
    }
    let src_ev = if src_ev_cnt > 0 {
        src_ev_sum / src_ev_cnt as f64
    } else {
        0.0
    };
    let src_chroma_ratio = if src_ca_sum > 0.0 {
        src_cb_sum / src_ca_sum
    } else {
        1.0
    };
    println!(
        "sources ({} files, {:.2}s): linear B-A mean_EV={:+.3}, chroma_ratio_B/A={:.3} ({src_px_cnt} px)",
        sources.len(),
        t_src.elapsed().as_secs_f64(),
        src_ev,
        src_chroma_ratio
    );

    #[derive(Clone)]
    enum LookKind {
        Builtin { id: String, slug: String },
        Film { id: String, stock: String },
    }

    let mut looks: Vec<LookKind> = builtin_look_list()
        .into_iter()
        .map(|info| {
            let slug = info
                .id
                .strip_prefix("builtin:")
                .unwrap_or(&info.id)
                .to_string();
            LookKind::Builtin { id: info.id, slug }
        })
        .collect();
    for stock in FILM_STOCKS {
        looks.push(LookKind::Film {
            id: format!("film:{}", stock.id),
            stock: stock.id.to_string(),
        });
    }
    if let Some(ref filter) = only_looks {
        looks.retain(|l| match l {
            LookKind::Builtin { id, slug } => filter.contains(id) || filter.contains(slug),
            LookKind::Film { id, stock } => filter.contains(id) || filter.contains(stock),
        });
    }

    let sheet_stems = ["P1100528", "P1100556", "P1100560", "P1100606"];
    println!("\nTable 1: A <-> B (unmatched)");
    println!(
        "{:<34} {:>7} {:>7} {:>7} {:>7} {:>8} {:>9}",
        "look", "time_s", "dR/255", "dG/255", "dB/255", "ev_B-A", "chroma_B/A"
    );

    struct LookMetrics {
        id: String,
        time_s: f64,
        unmatched: (f64, f64, f64, f64, f64),
        matched: (f64, f64, f64, f64, f64),
    }
    let mut all_metrics: Vec<LookMetrics> = Vec::with_capacity(looks.len());

    let format = OutputFormat::Jpeg { quality: 95 };

    let render_lut = |lin: &LinearProPhoto,
                      look: &rollchrome_core::media::develop::Look|
     -> Result<(Vec<u8>, RgbImage), String> {
        let dev = linear_to_developed_with(
            lin.width,
            lin.height,
            &lin.pixels,
            lin.orientation,
            lin.demosaic,
            ToneCurve::Base,
        )
        .map_err(|e| e.to_string())?;
        let rendered =
            render_sized(&dev, Some(look), format, Some(long_edge)).map_err(|e| e.to_string())?;
        let img = image::load_from_memory(&rendered.bytes)
            .map_err(|e| e.to_string())?
            .to_rgb8();
        Ok((rendered.bytes, img))
    };

    let render_stock = |lin: &LinearProPhoto, stock: &str| -> Result<(Vec<u8>, RgbImage), String> {
        let rendered_lin = render_film(
            &lin.pixels,
            lin.width,
            lin.height,
            stock,
            Grain::Off,
            0.0,
            FilmOutput::Srgb,
            FilmBackend::Auto,
            &film_data_dir,
        )
        .map_err(|e| e.to_string())?;
        let mut buf = Vec::with_capacity((lin.width * lin.height * 3) as usize);
        for px in rendered_lin {
            buf.push((px[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            buf.push((px[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            buf.push((px[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
        let full_img = RgbImage::from_raw(lin.width, lin.height, buf).ok_or("bad rgb8 buffer")?;
        let (nw, nh) = downscaled_size(lin.width, lin.height, long_edge);
        let img = if (nw, nh) != (lin.width, lin.height) {
            resize_rgb8(&full_img, nw, nh)?
        } else {
            full_img
        };
        let dyn_img = DynamicImage::ImageRgb8(img.clone());
        let bytes = encode(&dyn_img, &JpegOptions::deliverable(95)).map_err(|e| e.to_string())?;
        Ok((bytes, img))
    };

    for look_kind in &looks {
        let t_look = Instant::now();
        let (look_id, dir_name) = match look_kind {
            LookKind::Builtin { id, .. } => (id.as_str(), id.replace(':', "-")),
            LookKind::Film { id, .. } => (id.as_str(), id.replace(':', "-")),
        };
        let look_out = out_dir.join(&dir_name);
        std::fs::create_dir_all(&look_out)?;

        let builtin_opt = match look_kind {
            LookKind::Builtin { slug, .. } => Some(builtin_look(slug)?),
            LookKind::Film { .. } => None,
        };

        let results: Vec<(String, u16, RgbImage, RgbImage, RgbImage)> = match look_kind {
            LookKind::Builtin { .. } => {
                let lut = builtin_opt.as_ref().expect("builtin look");
                sources
                    .par_iter()
                    .map(
                        |s| -> Result<(String, u16, RgbImage, RgbImage, RgbImage), String> {
                            let (bytes_a, img_a) = render_lut(&s.linear_a, lut)?;
                            let (bytes_b, img_b) = render_lut(&s.linear_b, lut)?;
                            let (bytes_bm, img_bm) = render_lut(&s.linear_b_matched, lut)?;
                            std::fs::write(look_out.join(format!("{}_A.jpg", s.stem)), bytes_a)
                                .map_err(|e| e.to_string())?;
                            std::fs::write(look_out.join(format!("{}_B.jpg", s.stem)), bytes_b)
                                .map_err(|e| e.to_string())?;
                            std::fs::write(
                                look_out.join(format!("{}_B_matched.jpg", s.stem)),
                                bytes_bm,
                            )
                            .map_err(|e| e.to_string())?;
                            Ok((s.stem.clone(), s.linear_a.orientation, img_a, img_b, img_bm))
                        },
                    )
                    .collect::<Result<Vec<_>, _>>()?
            }
            LookKind::Film { stock, .. } => sources
                .iter()
                .map(
                    |s| -> Result<(String, u16, RgbImage, RgbImage, RgbImage), String> {
                        let (bytes_a, img_a) = render_stock(&s.linear_a, stock)?;
                        let (bytes_b, img_b) = render_stock(&s.linear_b, stock)?;
                        let (bytes_bm, img_bm) = render_stock(&s.linear_b_matched, stock)?;
                        std::fs::write(look_out.join(format!("{}_A.jpg", s.stem)), bytes_a)
                            .map_err(|e| e.to_string())?;
                        std::fs::write(look_out.join(format!("{}_B.jpg", s.stem)), bytes_b)
                            .map_err(|e| e.to_string())?;
                        std::fs::write(
                            look_out.join(format!("{}_B_matched.jpg", s.stem)),
                            bytes_bm,
                        )
                        .map_err(|e| e.to_string())?;
                        Ok((s.stem.clone(), s.linear_a.orientation, img_a, img_b, img_bm))
                    },
                )
                .collect::<Result<Vec<_>, _>>()?,
        };

        let compute_metrics = |use_matched: bool| -> (f64, f64, f64, f64, f64) {
            let (mut dr, mut dg, mut db, mut px_n) = (0.0f64, 0.0f64, 0.0f64, 0u64);
            let (mut ev_sum, mut ev_n) = (0.0f64, 0u64);
            let (mut ca_sum, mut cb_sum) = (0.0f64, 0.0f64);
            for (_, _, img_a, img_b, img_bm) in &results {
                let target = if use_matched { img_bm } else { img_b };
                let (w, h) = (
                    img_a.width().min(target.width()),
                    img_a.height().min(target.height()),
                );
                for y in 0..h {
                    for x in 0..w {
                        let pa = img_a.get_pixel(x, y).0;
                        let pb = target.get_pixel(x, y).0;
                        dr += (f64::from(pa[0]) - f64::from(pb[0])).abs();
                        dg += (f64::from(pa[1]) - f64::from(pb[1])).abs();
                        db += (f64::from(pa[2]) - f64::from(pb[2])).abs();
                        let ra = srgb_to_lin(f64::from(pa[0]) / 255.0);
                        let ga = srgb_to_lin(f64::from(pa[1]) / 255.0);
                        let ba = srgb_to_lin(f64::from(pa[2]) / 255.0);
                        let rb = srgb_to_lin(f64::from(pb[0]) / 255.0);
                        let gb = srgb_to_lin(f64::from(pb[1]) / 255.0);
                        let bb = srgb_to_lin(f64::from(pb[2]) / 255.0);
                        let la = 0.2126 * ra + 0.7152 * ga + 0.0722 * ba;
                        let lb = 0.2126 * rb + 0.7152 * gb + 0.0722 * bb;
                        if la > 0.02 {
                            ev_sum += ((lb + 1e-4) / (la + 1e-4)).log2();
                            ev_n += 1;
                        }
                        let ca =
                            f64::from(pa[0].max(pa[1]).max(pa[2]) - pa[0].min(pa[1]).min(pa[2]))
                                / 255.0;
                        let cb =
                            f64::from(pb[0].max(pb[1]).max(pb[2]) - pb[0].min(pb[1]).min(pb[2]))
                                / 255.0;
                        ca_sum += ca;
                        cb_sum += cb;
                        px_n += 1;
                    }
                }
            }
            let n = px_n.max(1) as f64;
            let ev_shift = if ev_n > 0 { ev_sum / ev_n as f64 } else { 0.0 };
            let chroma_ratio = if ca_sum > 0.0 { cb_sum / ca_sum } else { 1.0 };
            (dr / n, dg / n, db / n, ev_shift, chroma_ratio)
        };
        let m_unmatched = compute_metrics(false);
        let m_matched = compute_metrics(true);

        // Side-by-side sheet: 4 columns (P1100528, P1100556, P1100560, P1100606), A above B-matched.
        let mut cols: Vec<(&str, RgbImage, RgbImage)> = Vec::new();
        for stem in sheet_stems {
            if let Some((_, ori, a, _, bm)) = results.iter().find(|(st, _, _, _, _)| st == stem) {
                let ua = to_upright(a, u32::from(*ori));
                let ubm = to_upright(bm, u32::from(*ori));
                cols.push((stem, fit_width(&ua, 480)?, fit_width(&ubm, 480)?));
            }
        }
        if !cols.is_empty() {
            let pad = 16u32;
            let title_h = 26u32;
            let label_h = 24u32;
            let col_w = 480u32;
            let max_h = cols
                .iter()
                .map(|(_, a, b)| a.height().max(b.height()))
                .max()
                .unwrap_or(320);
            let total_w = pad + cols.len() as u32 * (col_w + pad);
            let total_h = pad + title_h + label_h + max_h + pad + label_h + max_h + pad;
            let mut sheet = ImageBuffer::from_pixel(total_w, total_h, Rgb([18, 18, 22]));
            draw_label(&mut sheet, pad, pad, look_id);
            let y_a_lbl = pad + title_h;
            for (idx, (stem, a, b)) in cols.iter().enumerate() {
                let x = pad + idx as u32 * (col_w + pad);
                draw_label(&mut sheet, x, y_a_lbl, &format!("A: {stem} (ROLLCHROME)"));
                let _ = sheet.copy_from(a, x, y_a_lbl + label_h);
                let y_b = y_a_lbl + label_h + max_h + pad;
                draw_label(&mut sheet, x, y_b, &format!("B: {stem} (APPLE, MATCHED)"));
                let _ = sheet.copy_from(b, x, y_b + label_h);
            }
            let sheet_bytes = encode(
                &DynamicImage::ImageRgb8(sheet),
                &JpegOptions::deliverable(92),
            )?;
            std::fs::write(
                out_dir.join("sheets").join(format!("{dir_name}.jpg")),
                sheet_bytes,
            )?;
        }

        let elapsed = t_look.elapsed().as_secs_f64();
        println!(
            "{:<34} {:>6.2}s {:>7.2} {:>7.2} {:>7.2} {:>+8.3} {:>9.3}",
            look_id,
            elapsed,
            m_unmatched.0,
            m_unmatched.1,
            m_unmatched.2,
            m_unmatched.3,
            m_unmatched.4
        );
        all_metrics.push(LookMetrics {
            id: look_id.to_string(),
            time_s: elapsed,
            unmatched: m_unmatched,
            matched: m_matched,
        });
    }

    println!("\nTable 2: A <-> B-matched");
    println!(
        "{:<34} {:>7} {:>7} {:>7} {:>7} {:>8} {:>9}",
        "look", "time_s", "dR/255", "dG/255", "dB/255", "ev_Bm-A", "chroma_Bm/A"
    );
    for m in &all_metrics {
        let _ = m.unmatched;
        println!(
            "{:<34} {:>6.2}s {:>7.2} {:>7.2} {:>7.2} {:>+8.3} {:>9.3}",
            m.id, m.time_s, m.matched.0, m.matched.1, m.matched.2, m.matched.3, m.matched.4
        );
    }

    Ok(())
}

#[cfg(target_os = "macos")]
fn srgb_to_lin(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(target_os = "macos")]
fn fit_width(img: &image::RgbImage, target_w: u32) -> Result<image::RgbImage, String> {
    let target_h = ((img.height() as f64 / img.width() as f64) * target_w as f64).round() as u32;
    resize_rgb8(img, target_w, target_h)
}

#[cfg(target_os = "macos")]
fn resize_rgb8(
    img: &image::RgbImage,
    target_w: u32,
    target_h: u32,
) -> Result<image::RgbImage, String> {
    use fast_image_resize as fr;
    let src = fr::images::Image::from_vec_u8(
        img.width(),
        img.height(),
        img.as_raw().clone(),
        fr::PixelType::U8x3,
    )
    .map_err(|e| e.to_string())?;
    let mut dst = fr::images::Image::new(target_w, target_h, fr::PixelType::U8x3);
    let mut resizer = fr::Resizer::new();
    let opts =
        fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3));
    resizer
        .resize(&src, &mut dst, Some(&opts))
        .map_err(|e| e.to_string())?;
    image::RgbImage::from_raw(target_w, target_h, dst.into_vec())
        .ok_or_else(|| "bad resize".to_string())
}

#[cfg(target_os = "macos")]
fn draw_label(img: &mut image::RgbImage, x0: u32, y0: u32, text: &str) {
    let mut x = x0;
    for ch in text.bytes() {
        let glyph = glyph_5x7(ch);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..5u32 {
                if (bits >> (4 - col)) & 1 == 1 {
                    for dy in 0..2u32 {
                        for dx in 0..2u32 {
                            let px = x + col * 2 + dx;
                            let py = y0 + row as u32 * 2 + dy;
                            if px < img.width() && py < img.height() {
                                img.put_pixel(px, py, image::Rgb([220, 224, 230]));
                            }
                        }
                    }
                }
            }
        }
        x += 12;
    }
}

#[cfg(target_os = "macos")]
fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        b'A' => [0x04, 0x0A, 0x11, 0x11, 0x1F, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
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
        b'S' => [0x0E, 0x11, 0x10, 0x0E, 0x01, 0x11, 0x0E],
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
        b':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        b',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        b'-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        _ => [0x00; 7],
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("look_sources is macOS-only");
    std::process::exit(1);
}
