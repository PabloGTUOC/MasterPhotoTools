//! Integration tests for rendering mask layers in export and preview (ML-2).

use phototools_core::error::Error;
use rollchrome_core::media::edit::{
    apply_recipe_with_mask_luts, downscale_image_buffer, eval_display_colour, AdjustmentRecipe,
    BakedDisplayColour, BlackAndWhite, ColorGrading, ColorWheel, CompiledGradingTable,
    CompiledLayers, CompiledMasks, CurvePoint, FilmGrain, Geometry, HslAdjustments, HslBand,
    ImageBuffer, LocalAdjustments, LocalDetail, LookEffects, Lut, LutRef, Mask, MaskComponent,
    MaskKind, MaskLayer, MaskOp, NormalizedCrop, PointColour, PreviewSession, PreviewStage, Stroke,
    ToneCurves, ToneCurvesTable, Vignette, DRAG_LIGHT_MAX_EDGE, DRAG_MAX_EDGE,
};
use rollchrome_core::tools::edit::export_edited_image;
use rollchrome_core::tools::lut_library::{import_lut, resolve_mask_luts, MaskLuts};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Instant;

const TEST_SOURCE_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn rich_image_8(w: u32, h: u32) -> ImageBuffer {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w.max(1) as f32;
            let fy = y as f32 / h.max(1) as f32;
            let r = (30.0 + fx * 200.0 + ((y * 7) % 19) as f32).clamp(0.0, 255.0) as u8;
            let g = (25.0 + fy * 195.0 + ((x * 5) % 23) as f32).clamp(0.0, 255.0) as u8;
            let b = (210.0 - fx * 165.0 + fy * 35.0).clamp(0.0, 255.0) as u8;
            data.extend_from_slice(&[r, g, b]);
        }
    }
    ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data,
    }
}

fn rich_image_16(w: u32, h: u32) -> ImageBuffer {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w.max(1) as f32;
            let fy = y as f32 / h.max(1) as f32;
            let r = (8000.0 + fx * 52000.0 + ((y * 173) % 4000) as f32).clamp(0.0, 65535.0) as u16;
            let g = (6500.0 + fy * 50000.0 + ((x * 131) % 4500) as f32).clamp(0.0, 65535.0) as u16;
            let b = (54000.0 - fx * 42000.0 + fy * 9000.0).clamp(0.0, 65535.0) as u16;
            data.extend_from_slice(&[r, g, b]);
        }
    }
    ImageBuffer::Rgb16 {
        width: w,
        height: h,
        data,
    }
}

/// Rich colour frame with a bright highlight spot on both halves so bloom has signal everywhere.
fn highlight_image_8(w: u32, h: u32) -> ImageBuffer {
    let mut img = rich_image_8(w, h);
    if let ImageBuffer::Rgb8 { ref mut data, .. } = img {
        for y in (h / 3)..(h * 2 / 3) {
            for x in (w / 8)..(w / 4) {
                let i = ((y * w + x) * 3) as usize;
                data[i] = 250;
                data[i + 1] = 248;
                data[i + 2] = 242;
            }
            for x in (w * 3 / 4)..(w * 7 / 8) {
                let i = ((y * w + x) * 3) as usize;
                data[i] = 250;
                data[i + 1] = 248;
                data[i + 2] = 242;
            }
        }
    }
    img
}

fn highlight_image_16(w: u32, h: u32) -> ImageBuffer {
    let mut img = rich_image_16(w, h);
    if let ImageBuffer::Rgb16 { ref mut data, .. } = img {
        for y in (h / 3)..(h * 2 / 3) {
            for x in (w / 8)..(w / 4) {
                let i = ((y * w + x) * 3) as usize;
                data[i] = 64500;
                data[i + 1] = 64000;
                data[i + 2] = 62500;
            }
            for x in (w * 3 / 4)..(w * 7 / 8) {
                let i = ((y * w + x) * 3) as usize;
                data[i] = 64500;
                data[i + 1] = 64000;
                data[i + 2] = 62500;
            }
        }
    }
    img
}

fn warm_lut(name: &str) -> Lut {
    let mut cube = format!("TITLE \"{name}\"\nLUT_3D_SIZE 5\n");
    for b in 0..5 {
        for g in 0..5 {
            for r in 0..5 {
                let rf = r as f32 / 4.0;
                let gf = g as f32 / 4.0;
                let bf = b as f32 / 4.0;
                let ro = (rf.powf(0.85) * 0.95 + 0.05).clamp(0.0, 1.0);
                let go = (gf * 0.92 + 0.03 + 0.05 * rf).clamp(0.0, 1.0);
                let bo = (bf * 0.78 + 0.02).clamp(0.0, 1.0);
                cube.push_str(&format!("{ro:.6} {go:.6} {bo:.6}\n"));
            }
        }
    }
    Lut::from_cube(name, cube.as_bytes()).unwrap()
}

fn swap_rb_lut(name: &str) -> Lut {
    let mut cube = format!("TITLE \"{name}\"\nLUT_3D_SIZE 3\n");
    for b in 0..3 {
        for g in 0..3 {
            for r in 0..3 {
                let rf = r as f32 / 2.0;
                let gf = g as f32 / 2.0;
                let bf = b as f32 / 2.0;
                cube.push_str(&format!("{bf:.6} {gf:.6} {rf:.6}\n"));
            }
        }
    }
    Lut::from_cube(name, cube.as_bytes()).unwrap()
}

fn cool_contrast_lut(name: &str) -> Lut {
    let mut cube = format!("TITLE \"{name}\"\nLUT_3D_SIZE 5\n");
    for b in 0..5 {
        for g in 0..5 {
            for r in 0..5 {
                let rf = r as f32 / 4.0;
                let gf = g as f32 / 4.0;
                let bf = b as f32 / 4.0;
                let ro = (rf * 0.80 + 0.02).clamp(0.0, 1.0);
                let go = (gf * 0.95 + 0.02).clamp(0.0, 1.0);
                let bo = (bf.powf(0.80) * 0.92 + 0.08).clamp(0.0, 1.0);
                cube.push_str(&format!("{ro:.6} {go:.6} {bo:.6}\n"));
            }
        }
    }
    Lut::from_cube(name, cube.as_bytes()).unwrap()
}

fn synthetic_lut_33(name: &str) -> Lut {
    let n = 33usize;
    let mut cube = format!("TITLE \"{name}\"\nLUT_3D_SIZE {n}\n");
    for b in 0..n {
        for g in 0..n {
            for r in 0..n {
                let rf = r as f32 / (n - 1) as f32;
                let gf = g as f32 / (n - 1) as f32;
                let bf = b as f32 / (n - 1) as f32;
                let ro = (rf * 0.95 + 0.03).clamp(0.0, 1.0);
                let go = (gf * 0.97 + 0.01).clamp(0.0, 1.0);
                let bo = (bf * 0.90 + 0.04).clamp(0.0, 1.0);
                cube.push_str(&format!("{ro:.5} {go:.5} {bo:.5}\n"));
            }
        }
    }
    Lut::from_cube(name, cube.as_bytes()).unwrap()
}

fn full_coverage_mask(id: &str, name: &str, layer: MaskLayer) -> Mask {
    Mask {
        id: id.into(),
        name: name.into(),
        kind: MaskKind::Linear {
            start: [0.0, 2.0],
            end: [0.0, 3.0],
        },
        invert: false,
        opacity: 1.0,
        enabled: true,
        adjustments: LocalAdjustments::default(),
        detail: LocalDetail::default(),
        layer,
        strokes: Vec::new(),
        components: Vec::new(),
    }
}

fn left_half_mask(id: &str, name: &str, layer: MaskLayer) -> Mask {
    Mask {
        id: id.into(),
        name: name.into(),
        kind: MaskKind::Linear {
            start: [0.46, 0.0],
            end: [0.48, 0.0],
        },
        invert: false,
        opacity: 1.0,
        enabled: true,
        adjustments: LocalAdjustments::default(),
        detail: LocalDetail::default(),
        layer,
        strokes: Vec::new(),
        components: Vec::new(),
    }
}

fn max_diff_image(a: &ImageBuffer, b: &ImageBuffer) -> i32 {
    match (a, b) {
        (ImageBuffer::Rgb8 { data: da, .. }, ImageBuffer::Rgb8 { data: db, .. }) => {
            assert_eq!(da.len(), db.len());
            da.iter()
                .zip(db.iter())
                .map(|(&x, &y)| (x as i32 - y as i32).abs())
                .max()
                .unwrap_or(0)
        }
        (ImageBuffer::Rgb16 { data: da, .. }, ImageBuffer::Rgb16 { data: db, .. }) => {
            assert_eq!(da.len(), db.len());
            da.iter()
                .zip(db.iter())
                .map(|(&x, &y)| (x as i32 - y as i32).abs())
                .max()
                .unwrap_or(0)
        }
        _ => panic!("mismatched ImageBuffer bit depths"),
    }
}

fn max_diff_rgba(a: &[u8], b: &[u8]) -> i32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| (x as i32 - y as i32).abs())
        .max()
        .unwrap_or(0)
}

fn rgba_to_rgb8(width: u32, height: u32, rgba: &[u8]) -> ImageBuffer {
    let mut data = Vec::with_capacity((width * height * 3) as usize);
    for px in rgba.as_chunks::<4>().0 {
        data.extend_from_slice(&px[0..3]);
    }
    ImageBuffer::Rgb8 {
        width,
        height,
        data,
    }
}

fn sample_curves() -> ToneCurves {
    ToneCurves {
        luma: vec![
            CurvePoint::new(0.0, 0.0),
            CurvePoint::new(0.25, 0.17),
            CurvePoint::new(0.75, 0.85),
            CurvePoint::new(1.0, 1.0),
        ],
        red: vec![
            CurvePoint::new(0.0, 0.0),
            CurvePoint::new(0.5, 0.62),
            CurvePoint::new(1.0, 1.0),
        ],
        ..Default::default()
    }
}

fn sample_hsl() -> HslAdjustments {
    HslAdjustments {
        red: HslBand {
            hue: 18.0,
            saturation: 30.0,
            luminance: -10.0,
        },
        blue: HslBand {
            hue: -22.0,
            saturation: 25.0,
            luminance: 14.0,
        },
        ..Default::default()
    }
}

fn sample_grading() -> ColorGrading {
    ColorGrading {
        shadows: ColorWheel {
            hue: 220.0,
            saturation: 0.35,
            luminance: -0.08,
        },
        midtones: ColorWheel {
            hue: 40.0,
            saturation: 0.20,
            luminance: 0.05,
        },
        highlights: ColorWheel {
            hue: 50.0,
            saturation: 0.25,
            luminance: 0.06,
        },
        global: ColorWheel {
            hue: 15.0,
            saturation: 0.10,
            luminance: 0.0,
        },
        blending: 55.0,
        balance: 8.0,
    }
}

fn sample_point_colours() -> Vec<PointColour> {
    vec![PointColour {
        hue: 264.0,
        chroma: 0.16,
        lightness: 0.55,
        range: 70.0,
        hue_shift: -35.0,
        saturation: 40.0,
        luminance: 18.0,
    }]
}

fn sample_looks() -> LookEffects {
    LookEffects {
        glow_amount: 40.0,
        glow_threshold: 55.0,
        glow_radius: 25.0,
        halation_amount: 25.0,
        halation_threshold: 65.0,
        halation_radius: 20.0,
        tone_mapper: Some("aces".into()),
    }
}

fn sample_vignette() -> Vignette {
    Vignette {
        amount: -45.0,
        midpoint: 45.0,
        roundness: 15.0,
        feather: 55.0,
    }
}

fn sample_grain() -> FilmGrain {
    FilmGrain {
        amount: 50.0,
        size: 25.0,
        roughness: 50.0,
    }
}

#[test]
fn a_pixel_no_mask_covers_takes_exactly_the_global_arithmetic() {
    let global_lut = cool_contrast_lut("global_cool.cube");
    let mask_lut = warm_lut("mask_warm.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(mask_lut.clone());

    let global_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        exposure: 0.2,
        contrast: 12.0,
        hue: 8.0,
        hsl: Some(sample_hsl()),
        curves: Some(sample_curves()),
        grading: Some(sample_grading()),
        lut: Some(LutRef {
            name: "global_cool.cube".into(),
            sha256: global_lut.sha256.clone(),
        }),
        lut_intensity: 0.6,
        vignette: Some(Vignette {
            amount: -20.0,
            ..Default::default()
        }),
        grain: Some(FilmGrain {
            amount: 20.0,
            ..Default::default()
        }),
        ..Default::default()
    };

    let every_tool_layer = MaskLayer {
        curves: Some(sample_curves()),
        hsl: Some(sample_hsl()),
        hue: -25.0,
        black_and_white: None,
        point_colours: sample_point_colours(),
        grading: Some(sample_grading()),
        lut: Some(LutRef {
            name: "mask_warm.cube".into(),
            sha256: mask_lut.sha256.clone(),
        }),
        lut_intensity: 0.8,
        looks: Some(sample_looks()),
        vignette: Some(sample_vignette()),
        grain: Some(sample_grain()),
    };

    let bw_layer = MaskLayer {
        black_and_white: Some(BlackAndWhite {
            red: 25.0,
            blue: -30.0,
            ..Default::default()
        }),
        ..Default::default()
    };

    for (case_name, layer) in [("all_colour_tools", every_tool_layer), ("bw", bw_layer)] {
        let masked_recipe = AdjustmentRecipe {
            masks: vec![left_half_mask("left_all", "Left All", layer)],
            ..global_recipe.clone()
        };

        for (depth_name, img) in [
            ("8-bit", highlight_image_8(128, 80)),
            ("16-bit", highlight_image_16(128, 80)),
        ] {
            let exp_plain = apply_recipe_with_mask_luts(
                &img,
                &global_recipe,
                Some(&global_lut),
                &MaskLuts::default(),
                1,
            )
            .unwrap();
            let exp_masked =
                apply_recipe_with_mask_luts(&img, &masked_recipe, Some(&global_lut), &mask_luts, 1)
                    .unwrap();

            let (w, h) = (img.width() as usize, img.height() as usize);
            let mut changed_inside = 0usize;
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 3;
                    match (&exp_plain, &exp_masked) {
                        (
                            ImageBuffer::Rgb8 { data: pa, .. },
                            ImageBuffer::Rgb8 { data: pb, .. },
                        ) => {
                            if x >= w / 2 + 4 {
                                assert_eq!(
                                    pa[i..i + 3],
                                    pb[i..i + 3],
                                    "export {depth_name} ({case_name}): uncovered pixel ({x},{y}) changed"
                                );
                            } else if x < w / 3 && pa[i..i + 3] != pb[i..i + 3] {
                                changed_inside += 1;
                            }
                        }
                        (
                            ImageBuffer::Rgb16 { data: pa, .. },
                            ImageBuffer::Rgb16 { data: pb, .. },
                        ) => {
                            if x >= w / 2 + 4 {
                                assert_eq!(
                                    pa[i..i + 3],
                                    pb[i..i + 3],
                                    "export {depth_name} ({case_name}): uncovered pixel ({x},{y}) changed"
                                );
                            } else if x < w / 3 && pa[i..i + 3] != pb[i..i + 3] {
                                changed_inside += 1;
                            }
                        }
                        _ => unreachable!(),
                    }
                }
            }
            assert!(
                changed_inside > 100,
                "export {depth_name} ({case_name}): mask must visibly alter covered region"
            );

            let session = PreviewSession::new(&img).unwrap();
            for stage in [PreviewStage::Drag, PreviewStage::Settle] {
                let f_plain = session
                    .render_with_mask_luts(
                        &global_recipe,
                        Some(&global_lut),
                        &MaskLuts::default(),
                        stage,
                    )
                    .unwrap();
                let f_masked = session
                    .render_with_mask_luts(&masked_recipe, Some(&global_lut), &mask_luts, stage)
                    .unwrap();
                let (pw, ph) = (f_plain.width as usize, f_plain.height as usize);
                let mut prev_changed_inside = 0usize;
                for y in 0..ph {
                    for x in 0..pw {
                        let i = (y * pw + x) * 4;
                        if x >= pw / 2 + 4 {
                            assert_eq!(
                                f_plain.bytes[i..i + 4],
                                f_masked.bytes[i..i + 4],
                                "preview {stage:?} {depth_name} ({case_name}): uncovered pixel ({x},{y}) changed"
                            );
                        } else if x < pw / 3 && f_plain.bytes[i..i + 3] != f_masked.bytes[i..i + 3]
                        {
                            prev_changed_inside += 1;
                        }
                    }
                }
                assert!(
                    prev_changed_inside > 100,
                    "preview {stage:?} {depth_name} ({case_name}): mask must visibly alter covered region"
                );
            }
        }
    }
}

#[test]
fn full_coverage_layer_equals_the_same_tool_applied_globally() {
    let lut = warm_lut("full_cov_warm.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let glow_only = LookEffects {
        glow_amount: 45.0,
        glow_threshold: 55.0,
        glow_radius: 25.0,
        ..Default::default()
    };

    let cases: Vec<(&str, AdjustmentRecipe, Option<&Lut>, MaskLayer)> = vec![
        (
            "curves",
            AdjustmentRecipe {
                curves: Some(sample_curves()),
                ..Default::default()
            },
            None,
            MaskLayer {
                curves: Some(sample_curves()),
                ..Default::default()
            },
        ),
        (
            "hsl",
            AdjustmentRecipe {
                hsl: Some(sample_hsl()),
                ..Default::default()
            },
            None,
            MaskLayer {
                hsl: Some(sample_hsl()),
                ..Default::default()
            },
        ),
        (
            "hue",
            AdjustmentRecipe {
                hue: 35.0,
                ..Default::default()
            },
            None,
            MaskLayer {
                hue: 35.0,
                ..Default::default()
            },
        ),
        (
            "black_and_white",
            AdjustmentRecipe {
                black_and_white: Some(BlackAndWhite {
                    red: 35.0,
                    green: -15.0,
                    blue: -25.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
            None,
            MaskLayer {
                black_and_white: Some(BlackAndWhite {
                    red: 35.0,
                    green: -15.0,
                    blue: -25.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "point_colour",
            AdjustmentRecipe {
                point_colours: sample_point_colours(),
                ..Default::default()
            },
            None,
            MaskLayer {
                point_colours: sample_point_colours(),
                ..Default::default()
            },
        ),
        (
            "grading",
            AdjustmentRecipe {
                grading: Some(sample_grading()),
                ..Default::default()
            },
            None,
            MaskLayer {
                grading: Some(sample_grading()),
                ..Default::default()
            },
        ),
        (
            "lut_0.7",
            AdjustmentRecipe {
                lut: Some(LutRef {
                    name: "full_cov_warm.cube".into(),
                    sha256: lut.sha256.clone(),
                }),
                lut_intensity: 0.7,
                ..Default::default()
            },
            Some(&lut),
            MaskLayer {
                lut: Some(LutRef {
                    name: "full_cov_warm.cube".into(),
                    sha256: lut.sha256.clone(),
                }),
                lut_intensity: 0.7,
                ..Default::default()
            },
        ),
        (
            "vignette",
            AdjustmentRecipe {
                vignette: Some(sample_vignette()),
                ..Default::default()
            },
            None,
            MaskLayer {
                vignette: Some(sample_vignette()),
                ..Default::default()
            },
        ),
        (
            "looks_glow",
            AdjustmentRecipe {
                looks: Some(glow_only.clone()),
                ..Default::default()
            },
            None,
            MaskLayer {
                looks: Some(glow_only),
                ..Default::default()
            },
        ),
    ];

    let img8 = highlight_image_8(96, 64);
    let img16 = highlight_image_16(96, 64);
    let session8 = PreviewSession::new(&img8).unwrap();
    let session16 = PreviewSession::new(&img16).unwrap();

    let id8 = apply_recipe_with_mask_luts(
        &img8,
        &AdjustmentRecipe::default(),
        None,
        &MaskLuts::default(),
        1,
    )
    .unwrap();

    for (tool_name, global_recipe, global_lut, layer) in cases {
        let local_recipe = AdjustmentRecipe {
            masks: vec![full_coverage_mask("full", tool_name, layer)],
            ..Default::default()
        };

        // Export 8-bit
        let g8 =
            apply_recipe_with_mask_luts(&img8, &global_recipe, global_lut, &MaskLuts::default(), 1)
                .unwrap();
        let l8 = apply_recipe_with_mask_luts(&img8, &local_recipe, None, &mask_luts, 1).unwrap();
        assert!(
            max_diff_image(&id8, &g8) > 3,
            "tool '{tool_name}': global tool must visibly change the test image"
        );
        let d8 = max_diff_image(&g8, &l8);
        assert!(
            d8 <= 1,
            "tool '{tool_name}' (export 8-bit): max channel diff {d8} exceeds 1 level"
        );

        // Export 16-bit
        let g16 = apply_recipe_with_mask_luts(
            &img16,
            &global_recipe,
            global_lut,
            &MaskLuts::default(),
            1,
        )
        .unwrap();
        let l16 = apply_recipe_with_mask_luts(&img16, &local_recipe, None, &mask_luts, 1).unwrap();
        let d16 = max_diff_image(&g16, &l16);
        assert!(
            d16 <= 1,
            "tool '{tool_name}' (export 16-bit): max channel diff {d16} exceeds 1 level"
        );

        // Preview Drag & Settle (8-bit and 16-bit sessions)
        for (depth, session) in [("8-bit", &session8), ("16-bit", &session16)] {
            for stage in [PreviewStage::Drag, PreviewStage::Settle] {
                let gp = session
                    .render_with_mask_luts(&global_recipe, global_lut, &MaskLuts::default(), stage)
                    .unwrap();
                let lp = session
                    .render_with_mask_luts(&local_recipe, None, &mask_luts, stage)
                    .unwrap();
                let dp = max_diff_rgba(&gp.bytes, &lp.bytes);
                assert!(
                    dp <= 1,
                    "tool '{tool_name}' (preview {stage:?} {depth}): max channel diff {dp} exceeds 1 level"
                );
            }
        }
    }
}

fn stats_and_corr(mask_deltas: &[f64], global_deltas: &[f64]) -> (f64, f64, f64) {
    assert_eq!(mask_deltas.len(), global_deltas.len());
    let n = mask_deltas.len() as f64;
    let mean_m = mask_deltas.iter().sum::<f64>() / n;
    let mean_g = global_deltas.iter().sum::<f64>() / n;
    let mut var_m = 0.0;
    let mut var_g = 0.0;
    let mut cov = 0.0;
    for (&dm, &dg) in mask_deltas.iter().zip(global_deltas.iter()) {
        let xm = dm - mean_m;
        let xg = dg - mean_g;
        var_m += xm * xm;
        var_g += xg * xg;
        cov += xm * xg;
    }
    let std_m = (var_m / n).sqrt();
    let std_g = (var_g / n).sqrt();
    let corr = if std_m > 0.0 && std_g > 0.0 {
        cov / (n * std_m * std_g)
    } else {
        1.0
    };
    (std_m, std_g, corr)
}

#[test]
fn a_mask_grain_acts_only_where_it_covers_and_matches_global_strength() {
    let (w, h) = (256u32, 128u32);
    let img8 = ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data: vec![128u8; (w * h * 3) as usize],
    };
    let img16 = ImageBuffer::Rgb16 {
        width: w,
        height: h,
        data: vec![32768u16; (w * h * 3) as usize],
    };

    let grain = FilmGrain {
        amount: 55.0,
        size: 20.0,
        roughness: 50.0,
    };

    let base_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        ..Default::default()
    };
    let global_recipe = AdjustmentRecipe {
        grain: Some(grain.clone()),
        ..base_recipe.clone()
    };
    let masked_recipe = AdjustmentRecipe {
        masks: vec![left_half_mask(
            "grain_mask_1",
            "Grain Mask",
            MaskLayer {
                grain: Some(grain),
                ..Default::default()
            },
        )],
        ..base_recipe.clone()
    };

    // Export 8-bit and 16-bit
    for (depth, img) in [("8-bit", &img8), ("16-bit", &img16)] {
        let un =
            apply_recipe_with_mask_luts(img, &base_recipe, None, &MaskLuts::default(), 1).unwrap();
        let gl = apply_recipe_with_mask_luts(img, &global_recipe, None, &MaskLuts::default(), 1)
            .unwrap();
        let mk = apply_recipe_with_mask_luts(img, &masked_recipe, None, &MaskLuts::default(), 1)
            .unwrap();

        let mut d_mask = Vec::new();
        let mut d_glob = Vec::new();

        for y in 0..h as usize {
            for x in 0..w as usize {
                let i = (y * w as usize + x) * 3;
                match (&un, &gl, &mk) {
                    (
                        ImageBuffer::Rgb8 { data: du, .. },
                        ImageBuffer::Rgb8 { data: dg, .. },
                        ImageBuffer::Rgb8 { data: dm, .. },
                    ) => {
                        if x >= (w as usize) / 2 + 6 {
                            assert_eq!(
                                dm[i..i + 3],
                                du[i..i + 3],
                                "export {depth}: outside grain mask must be byte-identical at ({x},{y})"
                            );
                        } else if x < (w as usize) * 2 / 5 {
                            d_mask.push(dm[i] as f64 - du[i] as f64);
                            d_glob.push(dg[i] as f64 - du[i] as f64);
                        }
                    }
                    (
                        ImageBuffer::Rgb16 { data: du, .. },
                        ImageBuffer::Rgb16 { data: dg, .. },
                        ImageBuffer::Rgb16 { data: dm, .. },
                    ) => {
                        if x >= (w as usize) / 2 + 6 {
                            assert_eq!(
                                dm[i..i + 3],
                                du[i..i + 3],
                                "export {depth}: outside grain mask must be byte-identical at ({x},{y})"
                            );
                        } else if x < (w as usize) * 2 / 5 {
                            d_mask.push(dm[i] as f64 - du[i] as f64);
                            d_glob.push(dg[i] as f64 - du[i] as f64);
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }

        let (std_m, std_g, corr) = stats_and_corr(&d_mask, &d_glob);
        assert!(std_g > 0.0, "export {depth}: global grain std must be > 0");
        let rel = (std_m - std_g).abs() / std_g;
        assert!(
            rel <= 0.10,
            "export {depth}: mask grain std {std_m:.3} differs from global {std_g:.3} by {:.1}% (>10%)",
            rel * 100.0
        );
        assert!(
            corr.abs() < 0.5,
            "export {depth}: mask grain pattern correlates too strongly with global grain (r={corr:.3})"
        );
    }

    // Preview Drag & Settle (8-bit and 16-bit)
    for (depth, img) in [("8-bit", &img8), ("16-bit", &img16)] {
        let session = PreviewSession::new(img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let un = session
                .render_with_mask_luts(&base_recipe, None, &MaskLuts::default(), stage)
                .unwrap();
            let gl = session
                .render_with_mask_luts(&global_recipe, None, &MaskLuts::default(), stage)
                .unwrap();
            let mk = session
                .render_with_mask_luts(&masked_recipe, None, &MaskLuts::default(), stage)
                .unwrap();

            let (pw, ph) = (un.width as usize, un.height as usize);
            let mut d_mask = Vec::new();
            let mut d_glob = Vec::new();
            for y in 0..ph {
                for x in 0..pw {
                    let i = (y * pw + x) * 4;
                    if x >= pw / 2 + 6 {
                        assert_eq!(
                            mk.bytes[i..i + 4],
                            un.bytes[i..i + 4],
                            "preview {stage:?} {depth}: outside grain mask must be byte-identical at ({x},{y})"
                        );
                    } else if x < pw * 2 / 5 {
                        d_mask.push(mk.bytes[i] as f64 - un.bytes[i] as f64);
                        d_glob.push(gl.bytes[i] as f64 - un.bytes[i] as f64);
                    }
                }
            }
            let (std_m, std_g, corr) = stats_and_corr(&d_mask, &d_glob);
            assert!(
                std_g > 0.0,
                "preview {stage:?} {depth}: global grain std must be > 0"
            );
            let rel = (std_m - std_g).abs() / std_g;
            assert!(
                rel <= 0.10,
                "preview {stage:?} {depth}: mask grain std {std_m:.3} differs from global {std_g:.3} by {:.1}%",
                rel * 100.0
            );
            assert!(
                corr.abs() < 0.5,
                "preview {stage:?} {depth}: mask grain correlates too strongly with global (r={corr:.3})"
            );
        }
    }
}

#[test]
fn half_opacity_blends_halfway_between_below_and_the_layer() {
    let lut = swap_rb_lut("half_op_swap.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let layer = MaskLayer {
        lut: Some(LutRef {
            name: "half_op_swap.cube".into(),
            sha256: lut.sha256.clone(),
        }),
        lut_intensity: 1.0,
        ..Default::default()
    };

    let base_recipe = AdjustmentRecipe::default();
    let full_recipe = AdjustmentRecipe {
        masks: vec![full_coverage_mask("full", "Full", layer.clone())],
        ..Default::default()
    };
    let mut half_mask = full_coverage_mask("half", "Half", layer);
    half_mask.opacity = 0.5;
    let half_recipe = AdjustmentRecipe {
        masks: vec![half_mask],
        ..Default::default()
    };

    for (depth, img) in [
        ("8-bit", rich_image_8(64, 48)),
        ("16-bit", rich_image_16(64, 48)),
    ] {
        let below =
            apply_recipe_with_mask_luts(&img, &base_recipe, None, &MaskLuts::default(), 1).unwrap();
        let full = apply_recipe_with_mask_luts(&img, &full_recipe, None, &mask_luts, 1).unwrap();
        let half = apply_recipe_with_mask_luts(&img, &half_recipe, None, &mask_luts, 1).unwrap();

        assert!(max_diff_image(&below, &full) > 20);

        let max_err = match (&below, &full, &half) {
            (
                ImageBuffer::Rgb8 { data: b, .. },
                ImageBuffer::Rgb8 { data: f, .. },
                ImageBuffer::Rgb8 { data: h, .. },
            ) => b
                .iter()
                .zip(f.iter())
                .zip(h.iter())
                .map(|((&bv, &fv), &hv)| {
                    let expected = (bv as f32 + fv as f32) * 0.5;
                    (hv as f32 - expected).abs()
                })
                .fold(0.0f32, f32::max),
            (
                ImageBuffer::Rgb16 { data: b, .. },
                ImageBuffer::Rgb16 { data: f, .. },
                ImageBuffer::Rgb16 { data: h, .. },
            ) => b
                .iter()
                .zip(f.iter())
                .zip(h.iter())
                .map(|((&bv, &fv), &hv)| {
                    let expected = (bv as f32 + fv as f32) * 0.5;
                    (hv as f32 - expected).abs()
                })
                .fold(0.0f32, f32::max),
            _ => unreachable!(),
        };
        assert!(
            max_err <= 1.0,
            "export {depth}: half opacity differed from mean by {max_err} (> 1 level)"
        );

        let session = PreviewSession::new(&img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let bp = session
                .render_with_mask_luts(&base_recipe, None, &MaskLuts::default(), stage)
                .unwrap();
            let fp = session
                .render_with_mask_luts(&full_recipe, None, &mask_luts, stage)
                .unwrap();
            let hp = session
                .render_with_mask_luts(&half_recipe, None, &mask_luts, stage)
                .unwrap();
            let mut prev_err = 0.0f32;
            for i in 0..bp.bytes.len() {
                if i % 4 == 3 {
                    continue;
                }
                let expected = (bp.bytes[i] as f32 + fp.bytes[i] as f32) * 0.5;
                prev_err = prev_err.max((hp.bytes[i] as f32 - expected).abs());
            }
            assert!(
                prev_err <= 1.0,
                "preview {stage:?} {depth}: half opacity differed from mean by {prev_err} (> 1 level)"
            );
        }
    }
}

#[test]
fn masks_stack_in_list_order() {
    let lut = swap_rb_lut("order_swap.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let mask_a = full_coverage_mask(
        "m_lut",
        "Swap R/B LUT",
        MaskLayer {
            lut: Some(LutRef {
                name: "order_swap.cube".into(),
                sha256: lut.sha256.clone(),
            }),
            lut_intensity: 1.0,
            ..Default::default()
        },
    );
    let mask_b = full_coverage_mask(
        "m_curve",
        "Red Boost Curve",
        MaskLayer {
            curves: Some(ToneCurves {
                red: vec![
                    CurvePoint::new(0.0, 0.0),
                    CurvePoint::new(0.5, 0.78),
                    CurvePoint::new(1.0, 1.0),
                ],
                ..Default::default()
            }),
            ..Default::default()
        },
    );

    let recipe_a = AdjustmentRecipe {
        masks: vec![mask_a.clone()],
        ..Default::default()
    };
    let recipe_b = AdjustmentRecipe {
        masks: vec![mask_b.clone()],
        ..Default::default()
    };
    let recipe_ab = AdjustmentRecipe {
        masks: vec![mask_a.clone(), mask_b.clone()],
        ..Default::default()
    };
    let recipe_ba = AdjustmentRecipe {
        masks: vec![mask_b, mask_a],
        ..Default::default()
    };

    for (depth, img) in [
        ("8-bit", rich_image_8(64, 48)),
        ("16-bit", rich_image_16(64, 48)),
    ] {
        let ab = apply_recipe_with_mask_luts(&img, &recipe_ab, None, &mask_luts, 1).unwrap();
        let ba = apply_recipe_with_mask_luts(&img, &recipe_ba, None, &mask_luts, 1).unwrap();
        assert!(
            max_diff_image(&ab, &ba) > 20,
            "export {depth}: non-commuting masks [A, B] and [B, A] must differ"
        );

        let a_only = apply_recipe_with_mask_luts(&img, &recipe_a, None, &mask_luts, 1).unwrap();
        let b_on_a =
            apply_recipe_with_mask_luts(&a_only, &recipe_b, None, &MaskLuts::default(), 1).unwrap();
        let diff = max_diff_image(&ab, &b_on_a);
        assert!(
            diff <= 2,
            "export {depth}: [A, B] must equal B applied after A within 2 levels (got {diff})"
        );

        let session = PreviewSession::new(&img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let p_ab = session
                .render_with_mask_luts(&recipe_ab, None, &mask_luts, stage)
                .unwrap();
            let p_ba = session
                .render_with_mask_luts(&recipe_ba, None, &mask_luts, stage)
                .unwrap();
            assert!(
                max_diff_rgba(&p_ab.bytes, &p_ba.bytes) > 20,
                "preview {stage:?} {depth}: [A, B] and [B, A] must differ"
            );

            let p_a = session
                .render_with_mask_luts(&recipe_a, None, &mask_luts, stage)
                .unwrap();
            let a_rgb = rgba_to_rgb8(p_a.width, p_a.height, &p_a.bytes);
            let session_a = PreviewSession::new(&a_rgb).unwrap();
            let p_b_on_a = session_a
                .render_with_mask_luts(&recipe_b, None, &MaskLuts::default(), stage)
                .unwrap();
            let p_diff = max_diff_rgba(&p_ab.bytes, &p_b_on_a.bytes);
            assert!(
                p_diff <= 2,
                "preview {stage:?} {depth}: [A, B] must equal B applied after A within 2 levels (got {p_diff})"
            );
        }
    }
}

#[test]
fn a_layer_acts_on_top_of_the_global_settings() {
    let lut_x = warm_lut("global_x.cube");
    let lut_y = swap_rb_lut("mask_y.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut_y.clone());

    let mask_y = full_coverage_mask(
        "mask_y",
        "Mask Y",
        MaskLayer {
            lut: Some(LutRef {
                name: "mask_y.cube".into(),
                sha256: lut_y.sha256.clone(),
            }),
            lut_intensity: 1.0,
            ..Default::default()
        },
    );

    let recipe_x = AdjustmentRecipe {
        lut: Some(LutRef {
            name: "global_x.cube".into(),
            sha256: lut_x.sha256.clone(),
        }),
        lut_intensity: 1.0,
        ..Default::default()
    };
    let recipe_y = AdjustmentRecipe {
        masks: vec![mask_y.clone()],
        ..Default::default()
    };
    let recipe_xy = AdjustmentRecipe {
        masks: vec![mask_y],
        ..recipe_x.clone()
    };

    for (depth, img) in [
        ("8-bit", rich_image_8(64, 48)),
        ("16-bit", rich_image_16(64, 48)),
    ] {
        let out_x =
            apply_recipe_with_mask_luts(&img, &recipe_x, Some(&lut_x), &MaskLuts::default(), 1)
                .unwrap();
        let out_y = apply_recipe_with_mask_luts(&img, &recipe_y, None, &mask_luts, 1).unwrap();
        let out_xy =
            apply_recipe_with_mask_luts(&img, &recipe_xy, Some(&lut_x), &mask_luts, 1).unwrap();
        let out_y_on_x =
            apply_recipe_with_mask_luts(&out_x, &recipe_y, None, &mask_luts, 1).unwrap();

        let diff_xy_vs_seq = max_diff_image(&out_xy, &out_y_on_x);
        assert!(
            diff_xy_vs_seq <= 2,
            "export {depth}: global X + mask Y must equal Y applied to X within 2 levels (got {diff_xy_vs_seq})"
        );
        assert!(
            max_diff_image(&out_xy, &out_y) > 10,
            "export {depth}: global X + mask Y must differ from Y alone"
        );

        let session = PreviewSession::new(&img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let px = session
                .render_with_mask_luts(&recipe_x, Some(&lut_x), &MaskLuts::default(), stage)
                .unwrap();
            let py = session
                .render_with_mask_luts(&recipe_y, None, &mask_luts, stage)
                .unwrap();
            let pxy = session
                .render_with_mask_luts(&recipe_xy, Some(&lut_x), &mask_luts, stage)
                .unwrap();
            let px_rgb = rgba_to_rgb8(px.width, px.height, &px.bytes);
            let session_x = PreviewSession::new(&px_rgb).unwrap();
            let py_on_x = session_x
                .render_with_mask_luts(&recipe_y, None, &mask_luts, stage)
                .unwrap();

            let pdiff = max_diff_rgba(&pxy.bytes, &py_on_x.bytes);
            assert!(
                pdiff <= 2,
                "preview {stage:?} {depth}: global X + mask Y must equal Y on X within 2 levels (got {pdiff})"
            );
            assert!(
                max_diff_rgba(&pxy.bytes, &py.bytes) > 10,
                "preview {stage:?} {depth}: global X + mask Y must differ from Y alone"
            );
        }
    }
}

#[test]
fn a_mask_lut_missing_from_the_library_is_refused_naming_the_mask() {
    let dir = tempfile::tempdir().unwrap();
    let lib_dir = dir.path().join("luts");
    std::fs::create_dir_all(&lib_dir).unwrap();

    // Import one unrelated LUT into the library so it is non-empty.
    let present_path = dir.path().join("present.cube");
    std::fs::write(
        &present_path,
        "TITLE \"Present\"\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n",
    )
    .unwrap();
    let present_entry = import_lut(&lib_dir, &present_path).unwrap();

    let missing_ref = LutRef {
        name: "KodachromeSky.cube".into(),
        sha256: "f".repeat(64),
    };
    let recipe = AdjustmentRecipe {
        masks: vec![
            full_coverage_mask(
                "ok_mask",
                "Present Mask",
                MaskLayer {
                    lut: Some(LutRef {
                        name: present_entry.name.clone(),
                        sha256: present_entry.sha256.clone(),
                    }),
                    lut_intensity: 0.9,
                    ..Default::default()
                },
            ),
            full_coverage_mask(
                "sky_mask",
                "Sky Grade",
                MaskLayer {
                    lut: Some(missing_ref.clone()),
                    lut_intensity: 0.75,
                    ..Default::default()
                },
            ),
        ],
        ..Default::default()
    };

    let err = resolve_mask_luts(&lib_dir, &recipe).unwrap_err();
    match err {
        Error::Refused(msg) => {
            assert!(
                msg.contains("KodachromeSky.cube"),
                "error must name missing LUT; got: {msg}"
            );
            assert!(
                msg.contains("Sky Grade"),
                "error must name the mask; got: {msg}"
            );
            assert!(
                msg.contains("no longer in the library"),
                "error must state LUT is no longer in the library; got: {msg}"
            );
        }
        other => panic!("expected Error::Refused, got {other:?}"),
    }

    // Disabled mask or intensity 0.0 does not require resolving the missing LUT.
    let mut disabled = recipe.clone();
    disabled.masks[1].enabled = false;
    let resolved = resolve_mask_luts(&lib_dir, &disabled).unwrap();
    assert_eq!(resolved.len(), 1);
    assert!(resolved.get(&present_entry.sha256).is_some());

    let mut zero_int = recipe;
    zero_int.masks[1].layer.lut_intensity = 0.0;
    let resolved_zero = resolve_mask_luts(&lib_dir, &zero_int).unwrap();
    assert_eq!(resolved_zero.len(), 1);
}

#[test]
fn a_mask_lut_not_passed_or_with_the_wrong_hash_is_refused_naming_the_mask() {
    let expected_lut = warm_lut("portrait_stock.cube");
    let wrong_lut = swap_rb_lut("other_stock.cube");
    assert_ne!(expected_lut.sha256, wrong_lut.sha256);

    let recipe = AdjustmentRecipe {
        masks: vec![full_coverage_mask(
            "m_portrait",
            "Portrait Look",
            MaskLayer {
                lut: Some(LutRef {
                    name: "portrait_stock.cube".into(),
                    sha256: expected_lut.sha256.clone(),
                }),
                lut_intensity: 0.85,
                ..Default::default()
            },
        )],
        ..Default::default()
    };

    let empty_luts = MaskLuts::default();
    let mut wrong_hash_luts = MaskLuts::new();
    wrong_hash_luts.insert(expected_lut.sha256.clone(), wrong_lut);

    for (depth, img) in [
        ("8-bit", rich_image_8(32, 24)),
        ("16-bit", rich_image_16(32, 24)),
    ] {
        // 1. Not passed — export
        let err = apply_recipe_with_mask_luts(&img, &recipe, None, &empty_luts, 1).unwrap_err();
        match err {
            Error::Refused(msg) => {
                assert!(
                    msg.contains("Portrait Look") && msg.contains("portrait_stock.cube"),
                    "export {depth} missing LUT error must name mask and LUT; got: {msg}"
                );
            }
            other => panic!("expected Error::Refused, got {other:?}"),
        }

        // 2. Wrong hash — export
        let err =
            apply_recipe_with_mask_luts(&img, &recipe, None, &wrong_hash_luts, 1).unwrap_err();
        match err {
            Error::Refused(msg) => {
                assert!(
                    msg.contains("Portrait Look") && msg.contains("mismatch"),
                    "export {depth} wrong-hash error must name mask and mismatch; got: {msg}"
                );
            }
            other => panic!("expected Error::Refused, got {other:?}"),
        }

        // 3. Preview Drag & Settle
        let session = PreviewSession::new(&img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let err_missing = session
                .render_with_mask_luts(&recipe, None, &empty_luts, stage)
                .unwrap_err();
            match err_missing {
                Error::Refused(msg) => {
                    assert!(
                        msg.contains("Portrait Look") && msg.contains("portrait_stock.cube"),
                        "preview {stage:?} {depth} missing LUT error must name mask and LUT; got: {msg}"
                    );
                }
                other => panic!("expected Error::Refused, got {other:?}"),
            }

            let err_wrong = session
                .render_with_mask_luts(&recipe, None, &wrong_hash_luts, stage)
                .unwrap_err();
            match err_wrong {
                Error::Refused(msg) => {
                    assert!(
                        msg.contains("Portrait Look") && msg.contains("mismatch"),
                        "preview {stage:?} {depth} wrong-hash error must name mask and mismatch; got: {msg}"
                    );
                }
                other => panic!("expected Error::Refused, got {other:?}"),
            }
        }
    }

    // Also verify file export writes nothing when refused.
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("photo.jpg");
    image::RgbImage::from_pixel(16, 16, image::Rgb([120, 120, 120]))
        .save(&src)
        .unwrap();
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let err = export_edited_image(&src, &recipe, None, &empty_luts, &out_dir).unwrap_err();
    assert!(err.to_string().contains("Portrait Look"));
    assert_eq!(std::fs::read_dir(&out_dir).unwrap().count(), 0);
}

#[test]
fn export_matches_preview_with_eight_layered_masks() {
    let lut_warm = warm_lut("eight_warm.cube");
    let lut_cool = cool_contrast_lut("eight_cool.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut_warm.clone());
    mask_luts.insert_lut(lut_cool.clone());

    // Smooth 1600×1066 colour gradient + soft highlight disc so Drag downscales (1280×852)
    // and Settle stays full resolution (1600×1066), without fine high-contrast aliasing.
    let (w, h) = (1600u32, 1066u32);
    let make_smooth_8 = || -> ImageBuffer {
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.4;
        for y in 0..h {
            let fy = y as f32 / h as f32;
            for x in 0..w {
                let fx = x as f32 / w as f32;
                let dx = (x as f32 - cx) / 140.0;
                let dy = (y as f32 - cy) / 140.0;
                let spot = (-(dx * dx + dy * dy)).exp() * 140.0;
                let r = (35.0 + fx * 150.0 + spot).clamp(0.0, 255.0) as u8;
                let g = (40.0 + fy * 140.0 + spot).clamp(0.0, 255.0) as u8;
                let b = (175.0 - fx * 110.0 + fy * 30.0 + spot).clamp(0.0, 255.0) as u8;
                data.extend_from_slice(&[r, g, b]);
            }
        }
        ImageBuffer::Rgb8 {
            width: w,
            height: h,
            data,
        }
    };
    let make_smooth_16 = || -> ImageBuffer {
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.4;
        for y in 0..h {
            let fy = y as f32 / h as f32;
            for x in 0..w {
                let fx = x as f32 / w as f32;
                let dx = (x as f32 - cx) / 140.0;
                let dy = (y as f32 - cy) / 140.0;
                let spot = (-(dx * dx + dy * dy)).exp() * 36000.0;
                let r = (9000.0 + fx * 38000.0 + spot).clamp(0.0, 65535.0) as u16;
                let g = (10000.0 + fy * 36000.0 + spot).clamp(0.0, 65535.0) as u16;
                let b = (45000.0 - fx * 28000.0 + fy * 8000.0 + spot).clamp(0.0, 65535.0) as u16;
                data.extend_from_slice(&[r, g, b]);
            }
        }
        ImageBuffer::Rgb16 {
            width: w,
            height: h,
            data,
        }
    };

    let eight_masks = vec![
        // 1. Linear: curves + grading
        Mask {
            id: "m1_linear".into(),
            name: "Sky Linear".into(),
            kind: MaskKind::Linear {
                start: [0.5, 0.05],
                end: [0.5, 0.55],
            },
            invert: false,
            opacity: 0.85,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                curves: Some(sample_curves()),
                grading: Some(sample_grading()),
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        },
        // 2. Radial: HSL + hue
        Mask {
            id: "m2_radial".into(),
            name: "Center Radial".into(),
            kind: MaskKind::Radial {
                center: [0.5, 0.5],
                radius_x: 0.35,
                radius_y: 0.25,
                angle: 15.0,
                feather: 0.5,
            },
            invert: false,
            opacity: 0.9,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                hsl: Some(sample_hsl()),
                hue: 12.0,
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        },
        // 3. Brush: 3D LUT
        Mask {
            id: "m3_brush".into(),
            name: "Brush Warm".into(),
            kind: MaskKind::Brush,
            invert: false,
            opacity: 0.8,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                lut: Some(LutRef {
                    name: "eight_warm.cube".into(),
                    sha256: lut_warm.sha256.clone(),
                }),
                lut_intensity: 0.75,
                ..Default::default()
            },
            strokes: vec![Stroke {
                points: vec![[0.2, 0.3], [0.5, 0.5], [0.8, 0.7]],
                radius: 0.14,
                feather: 0.6,
                flow: 0.85,
                erase: false,
            }],
            components: Vec::new(),
        },
        // 4. LuminanceRange: curves + vignette
        Mask {
            id: "m4_luma".into(),
            name: "Midtone Luma".into(),
            kind: MaskKind::LuminanceRange {
                low: 0.35,
                high: 0.75,
                feather: 0.15,
            },
            invert: false,
            opacity: 0.7,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                curves: Some(ToneCurves {
                    luma: vec![
                        CurvePoint::new(0.0, 0.0),
                        CurvePoint::new(0.5, 0.56),
                        CurvePoint::new(1.0, 1.0),
                    ],
                    ..Default::default()
                }),
                vignette: Some(Vignette {
                    amount: -25.0,
                    midpoint: 50.0,
                    roundness: 0.0,
                    feather: 60.0,
                }),
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        },
        // 5. ColourRange: point colours + HSL
        Mask {
            id: "m5_colour".into(),
            name: "Blue Range".into(),
            kind: MaskKind::ColourRange {
                hue: 260.0,
                chroma: 0.15,
                lightness: 0.55,
                range: 65.0,
            },
            invert: false,
            opacity: 0.85,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                point_colours: sample_point_colours(),
                hsl: Some(HslAdjustments {
                    blue: HslBand {
                        hue: 10.0,
                        saturation: 15.0,
                        luminance: -5.0,
                    },
                    ..Default::default()
                }),
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        },
        // 6. Inverted Linear: partial B&W
        Mask {
            id: "m6_bw".into(),
            name: "Bottom B&W".into(),
            kind: MaskKind::Linear {
                start: [0.5, 0.3],
                end: [0.5, 0.85],
            },
            invert: true,
            opacity: 0.45,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                black_and_white: Some(BlackAndWhite {
                    red: 15.0,
                    blue: -15.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        },
        // 7. Radial with Subtract component: cool LUT + grading
        Mask {
            id: "m7_comp".into(),
            name: "Ring Cool".into(),
            kind: MaskKind::Radial {
                center: [0.35, 0.6],
                radius_x: 0.30,
                radius_y: 0.25,
                angle: -10.0,
                feather: 0.4,
            },
            invert: false,
            opacity: 0.75,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                grading: Some(ColorGrading {
                    midtones: ColorWheel {
                        hue: 200.0,
                        saturation: 0.2,
                        luminance: 0.0,
                    },
                    ..Default::default()
                }),
                lut: Some(LutRef {
                    name: "eight_cool.cube".into(),
                    sha256: lut_cool.sha256.clone(),
                }),
                lut_intensity: 0.55,
                ..Default::default()
            },
            strokes: Vec::new(),
            components: vec![MaskComponent {
                op: MaskOp::Subtract,
                kind: MaskKind::Radial {
                    center: [0.35, 0.6],
                    radius_x: 0.12,
                    radius_y: 0.10,
                    angle: 0.0,
                    feather: 0.4,
                },
                invert: false,
            }],
        },
        // 8. Linear diagonal: vignette + hue
        Mask {
            id: "m8_diag".into(),
            name: "Corner Vignette".into(),
            kind: MaskKind::Linear {
                start: [0.1, 0.1],
                end: [0.9, 0.9],
            },
            invert: false,
            opacity: 0.65,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                hue: -14.0,
                vignette: Some(Vignette {
                    amount: 20.0,
                    midpoint: 40.0,
                    roundness: -20.0,
                    feather: 50.0,
                }),
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        },
    ];
    assert_eq!(eight_masks.len(), 8);

    let recipe_no_looks = AdjustmentRecipe {
        exposure: 0.15,
        contrast: 8.0,
        masks: eight_masks.clone(),
        ..Default::default()
    };

    let mut masks_with_look = eight_masks;
    masks_with_look[1].layer.looks = Some(LookEffects {
        glow_amount: 35.0,
        glow_threshold: 60.0,
        glow_radius: 25.0,
        halation_amount: 25.0,
        halation_threshold: 70.0,
        halation_radius: 20.0,
        tone_mapper: None,
    });
    let recipe_with_look = AdjustmentRecipe {
        exposure: 0.15,
        contrast: 8.0,
        masks: masks_with_look,
        ..Default::default()
    };

    let measure_mean_diff = |export: &ImageBuffer,
                             preview: &rollchrome_core::media::edit::RgbaFrame|
     -> f32 {
        let down = downscale_image_buffer(export, preview.width.max(preview.height)).unwrap();
        assert_eq!(
            (down.width(), down.height()),
            (preview.width, preview.height)
        );
        let mut sum = 0.0f64;
        let n = (preview.width * preview.height) as usize;
        match &down {
            ImageBuffer::Rgb8 { data, .. } => {
                for i in 0..n {
                    let d: f32 = (0..3)
                        .map(|c| (preview.bytes[i * 4 + c] as f32 - data[i * 3 + c] as f32).abs())
                        .sum::<f32>()
                        / 3.0;
                    sum += d as f64;
                }
            }
            ImageBuffer::Rgb16 { data, .. } => {
                for i in 0..n {
                    let d: f32 = (0..3)
                        .map(|c| {
                            let exp_8 = (data[i * 3 + c] as f32) * (255.0 / 65535.0);
                            (preview.bytes[i * 4 + c] as f32 - exp_8).abs()
                        })
                        .sum::<f32>()
                        / 3.0;
                    sum += d as f64;
                }
            }
        }
        (sum / n as f64) as f32
    };

    for (depth, img) in [("8-bit", make_smooth_8()), ("16-bit", make_smooth_16())] {
        let session = PreviewSession::new(&img).unwrap();

        // Without looks: ΔE <= 1.5 (ED-16 pattern)
        let exp_nl =
            apply_recipe_with_mask_luts(&img, &recipe_no_looks, None, &mask_luts, 1).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let prev_nl = session
                .render_with_mask_luts(&recipe_no_looks, None, &mask_luts, stage)
                .unwrap();
            let mean = measure_mean_diff(&exp_nl, &prev_nl);
            assert!(
                mean <= 1.5,
                "{depth} {stage:?} (8 layered masks, no looks): mean diff {mean:.3} exceeds 1.5"
            );
        }

        // With one look added: tolerance matches `glow_and_halation_decay_smoothly_and_scale_with_image_resolution` (mean <= 1.5)
        let exp_lk =
            apply_recipe_with_mask_luts(&img, &recipe_with_look, None, &mask_luts, 1).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let prev_lk = session
                .render_with_mask_luts(&recipe_with_look, None, &mask_luts, stage)
                .unwrap();
            let mean = measure_mean_diff(&exp_lk, &prev_lk);
            assert!(
                mean <= 1.5,
                "{depth} {stage:?} (8 layered masks + 1 look): mean diff {mean:.3} exceeds 1.5"
            );
        }
    }
}

fn marked_frame_8(w: u32, h: u32, marker: [f32; 2]) -> ImageBuffer {
    let (mx, my) = ((marker[0] * w as f32) as i64, (marker[1] * h as f32) as i64);
    let half = (w.max(h) / 50) as i64;
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if (x - mx).abs() <= half && (y - my).abs() <= half {
                data.extend_from_slice(&[230, 20, 20]);
            } else {
                let v = (80 + (x * 50 / w as i64) + (y * 30 / h as i64)) as u8;
                data.extend_from_slice(&[v, v, v]);
            }
        }
    }
    ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data,
    }
}

fn marked_frame_16(w: u32, h: u32, marker: [f32; 2]) -> ImageBuffer {
    let (mx, my) = ((marker[0] * w as f32) as i64, (marker[1] * h as f32) as i64);
    let half = (w.max(h) / 50) as i64;
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if (x - mx).abs() <= half && (y - my).abs() <= half {
                data.extend_from_slice(&[59000, 5140, 5140]);
            } else {
                let v = ((80 + (x * 50 / w as i64) + (y * 30 / h as i64)) as u16) * 257;
                data.extend_from_slice(&[v, v, v]);
            }
        }
    }
    ImageBuffer::Rgb16 {
        width: w,
        height: h,
        data,
    }
}

fn centroid(w: u32, h: u32, weight: impl Fn(usize) -> f32) -> (f32, f32) {
    let (mut sx, mut sy, mut sw) = (0.0f64, 0.0f64, 0.0f64);
    for y in 0..h {
        for x in 0..w {
            let k = weight((y * w + x) as usize).max(0.0) as f64;
            sx += k * (x as f64 + 0.5);
            sy += k * (y as f64 + 0.5);
            sw += k;
        }
    }
    assert!(sw > 0.0, "nothing to locate");
    ((sx / sw) as f32, (sy / sw) as f32)
}

#[test]
fn layered_masks_follow_a_crop_and_a_rotation() {
    let at = [0.3, 0.35];
    let lut = warm_lut("geom_layer.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let layer_mask = Mask {
        id: "rad_layer".into(),
        name: "Radial Layer".into(),
        kind: MaskKind::Radial {
            center: at,
            radius_x: 0.07,
            radius_y: 0.07,
            angle: 0.0,
            feather: 0.3,
        },
        invert: false,
        opacity: 1.0,
        enabled: true,
        adjustments: LocalAdjustments::default(),
        detail: LocalDetail::default(),
        layer: MaskLayer {
            curves: Some(ToneCurves {
                luma: vec![
                    CurvePoint::new(0.0, 0.0),
                    CurvePoint::new(0.4, 0.72),
                    CurvePoint::new(1.0, 1.0),
                ],
                ..Default::default()
            }),
            lut: Some(LutRef {
                name: "geom_layer.cube".into(),
                sha256: lut.sha256.clone(),
            }),
            lut_intensity: 0.8,
            ..Default::default()
        },
        strokes: Vec::new(),
        components: Vec::new(),
    };

    let geometries: Vec<(&str, Option<Geometry>, u32)> = vec![
        (
            "crop",
            Some(Geometry {
                crop: Some(NormalizedCrop {
                    x: 0.1,
                    y: 0.2,
                    width: 0.6,
                    height: 0.7,
                }),
                ..Default::default()
            }),
            1,
        ),
        (
            "rotate 90",
            Some(Geometry {
                rotate: 90,
                ..Default::default()
            }),
            1,
        ),
        (
            "straighten 8 and flip",
            Some(Geometry {
                straighten: 8.0,
                flip_h: true,
                ..Default::default()
            }),
            1,
        ),
        ("EXIF orientation 6", Some(Geometry::default()), 6),
    ];

    for (depth, img) in [
        ("8-bit", marked_frame_8(600, 400, at)),
        ("16-bit", marked_frame_16(600, 400, at)),
    ] {
        for (name, geometry, orientation) in &geometries {
            let base = AdjustmentRecipe {
                geometry: geometry.clone(),
                ..Default::default()
            };
            let masked = AdjustmentRecipe {
                masks: vec![layer_mask.clone()],
                ..base.clone()
            };

            // Export check
            let exp_plain =
                apply_recipe_with_mask_luts(&img, &base, None, &MaskLuts::default(), *orientation)
                    .unwrap();
            let exp_lit =
                apply_recipe_with_mask_luts(&img, &masked, None, &mask_luts, *orientation).unwrap();
            let (ew, eh) = (exp_plain.width(), exp_plain.height());
            let (marker_e, effect_e) = match (&exp_plain, &exp_lit) {
                (ImageBuffer::Rgb8 { data: p, .. }, ImageBuffer::Rgb8 { data: l, .. }) => {
                    let m = centroid(ew, eh, |i| {
                        if p[i * 3] > 150 && p[i * 3 + 1] < 90 {
                            1.0
                        } else {
                            0.0
                        }
                    });
                    let e = centroid(ew, eh, |i| {
                        let sum =
                            |d: &[u8]| d[i * 3] as f32 + d[i * 3 + 1] as f32 + d[i * 3 + 2] as f32;
                        sum(l) - sum(p)
                    });
                    (m, e)
                }
                (ImageBuffer::Rgb16 { data: p, .. }, ImageBuffer::Rgb16 { data: l, .. }) => {
                    let m = centroid(ew, eh, |i| {
                        if p[i * 3] > 38000 && p[i * 3 + 1] < 23000 {
                            1.0
                        } else {
                            0.0
                        }
                    });
                    let e = centroid(ew, eh, |i| {
                        let sum =
                            |d: &[u16]| d[i * 3] as f32 + d[i * 3 + 1] as f32 + d[i * 3 + 2] as f32;
                        sum(l) - sum(p)
                    });
                    (m, e)
                }
                _ => unreachable!(),
            };
            let dist_e =
                ((marker_e.0 - effect_e.0).powi(2) + (marker_e.1 - effect_e.1).powi(2)).sqrt();
            assert!(
                dist_e < 3.0,
                "export {depth} ({name}): effect centroid {effect_e:?} missed marker {marker_e:?} (dist={dist_e:.2})"
            );

            // Preview Drag & Settle check
            let session =
                PreviewSession::from_image_buffer_with_orientation(&img, *orientation).unwrap();
            for stage in [PreviewStage::Drag, PreviewStage::Settle] {
                let plain = session
                    .render_with_mask_luts(&base, None, &MaskLuts::default(), stage)
                    .unwrap();
                let lit = session
                    .render_with_mask_luts(&masked, None, &mask_luts, stage)
                    .unwrap();
                let (pw, ph) = (plain.width, plain.height);
                let marker_p = centroid(pw, ph, |i| {
                    let p = &plain.bytes[i * 4..i * 4 + 3];
                    if p[0] > 150 && p[1] < 90 {
                        1.0
                    } else {
                        0.0
                    }
                });
                let effect_p = centroid(pw, ph, |i| {
                    let sum = |b: &[u8]| b[0] as f32 + b[1] as f32 + b[2] as f32;
                    sum(&lit.bytes[i * 4..i * 4 + 3]) - sum(&plain.bytes[i * 4..i * 4 + 3])
                });
                let dist_p =
                    ((marker_p.0 - effect_p.0).powi(2) + (marker_p.1 - effect_p.1).powi(2)).sqrt();
                assert!(
                    dist_p < 3.0,
                    "preview {stage:?} {depth} ({name}): effect centroid {effect_p:?} missed marker {marker_p:?} (dist={dist_p:.2})"
                );
            }
        }
    }
}

#[test]
fn a_range_mask_does_not_move_with_its_own_layer() {
    let (w, h) = (64u32, 64u32);
    let mut data8 = Vec::with_capacity((w * h * 3) as usize);
    let mut data16 = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let base = 40.0 + (x as f32 / (w - 1) as f32) * 180.0;
            let wave = (y as f32 * 0.3).sin() * 6.0;
            let r = (base + wave).clamp(0.0, 255.0);
            let g = (base + wave + 4.0).clamp(0.0, 255.0);
            let b = (base + wave + 8.0).clamp(0.0, 255.0);
            data8.extend_from_slice(&[r as u8, g as u8, b as u8]);
            data16.extend_from_slice(&[(r * 257.0) as u16, (g * 257.0) as u16, (b * 257.0) as u16]);
        }
    }
    let img8 = ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data: data8,
    };
    let img16 = ImageBuffer::Rgb16 {
        width: w,
        height: h,
        data: data16,
    };

    let lifting_curve = ToneCurves {
        luma: vec![
            CurvePoint::new(0.0, 0.0),
            CurvePoint::new(0.5, 0.85),
            CurvePoint::new(1.0, 1.0),
        ],
        ..Default::default()
    };
    let blue_probe = ColorGrading {
        global: ColorWheel {
            hue: 264.0,
            saturation: 0.8,
            luminance: 0.0,
        },
        ..Default::default()
    };

    let make_recipe = |dehaze: f32, with_curve: bool, with_probe: bool| AdjustmentRecipe {
        masks: vec![Mask {
            id: "luma_range".into(),
            name: "Luma Range".into(),
            kind: MaskKind::LuminanceRange {
                low: 0.45,
                high: 0.75,
                feather: 0.0,
            },
            invert: false,
            opacity: 1.0,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail {
                dehaze,
                ..Default::default()
            },
            layer: MaskLayer {
                curves: with_curve.then(|| lifting_curve.clone()),
                grading: with_probe.then(|| blue_probe.clone()),
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        }],
        ..Default::default()
    };

    let total_px = (w * h) as usize;
    let affected_img = |a: &ImageBuffer, b: &ImageBuffer| -> Vec<usize> {
        match (a, b) {
            (ImageBuffer::Rgb8 { data: da, .. }, ImageBuffer::Rgb8 { data: db, .. }) => (0
                ..total_px)
                .filter(|&px| {
                    let i = px * 3;
                    da[i] != db[i] || da[i + 1] != db[i + 1] || da[i + 2] != db[i + 2]
                })
                .collect(),
            (ImageBuffer::Rgb16 { data: da, .. }, ImageBuffer::Rgb16 { data: db, .. }) => (0
                ..total_px)
                .filter(|&px| {
                    let i = px * 3;
                    da[i] != db[i] || da[i + 1] != db[i + 1] || da[i + 2] != db[i + 2]
                })
                .collect(),
            _ => unreachable!(),
        }
    };
    let affected_rgba = |a: &[u8], b: &[u8]| -> Vec<usize> {
        (0..total_px)
            .filter(|&px| {
                let i = px * 4;
                a[i] != b[i] || a[i + 1] != b[i + 1] || a[i + 2] != b[i + 2]
            })
            .collect()
    };

    for (depth, img) in [("8-bit", &img8), ("16-bit", &img16)] {
        // Export:
        // (a) Selection under dehaze=0 vs dehaze=100 (where composite != base) must be identical.
        let e_0_off = apply_recipe_with_mask_luts(
            img,
            &make_recipe(0.0, false, false),
            None,
            &MaskLuts::default(),
            1,
        )
        .unwrap();
        let e_0_on = apply_recipe_with_mask_luts(
            img,
            &make_recipe(0.0, true, false),
            None,
            &MaskLuts::default(),
            1,
        )
        .unwrap();
        let e_100_off = apply_recipe_with_mask_luts(
            img,
            &make_recipe(100.0, false, false),
            None,
            &MaskLuts::default(),
            1,
        )
        .unwrap();
        let e_100_on = apply_recipe_with_mask_luts(
            img,
            &make_recipe(100.0, true, false),
            None,
            &MaskLuts::default(),
            1,
        )
        .unwrap();

        let set_base = affected_img(&e_0_off, &e_0_on);
        let set_dehaze = affected_img(&e_100_off, &e_100_on);
        assert!(
            set_base.len() >= 500 && set_base.len() < total_px,
            "export {depth}: meaningful subset must be selected (got {} of {total_px})",
            set_base.len()
        );
        assert_eq!(
            set_base, set_dehaze,
            "export {depth}: luminance-range mask selection must read base, not composite"
        );

        // (b) Probing with curve at rest vs curve at full strength selects the exact same pixels.
        let e_rest_probe = apply_recipe_with_mask_luts(
            img,
            &make_recipe(100.0, false, true),
            None,
            &MaskLuts::default(),
            1,
        )
        .unwrap();
        let e_full_probe = apply_recipe_with_mask_luts(
            img,
            &make_recipe(100.0, true, true),
            None,
            &MaskLuts::default(),
            1,
        )
        .unwrap();
        let set_probe_rest = affected_img(&e_100_off, &e_rest_probe);
        let set_probe_full = affected_img(&e_100_on, &e_full_probe);
        assert_eq!(
            set_probe_rest, set_probe_full,
            "export {depth}: luminance-range mask must select the same pixels with curve at rest and at full strength"
        );

        // Preview Drag & Settle:
        let session = PreviewSession::new(img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let p_0_off = session
                .render_with_mask_luts(
                    &make_recipe(0.0, false, false),
                    None,
                    &MaskLuts::default(),
                    stage,
                )
                .unwrap();
            let p_0_on = session
                .render_with_mask_luts(
                    &make_recipe(0.0, true, false),
                    None,
                    &MaskLuts::default(),
                    stage,
                )
                .unwrap();
            let p_100_off = session
                .render_with_mask_luts(
                    &make_recipe(100.0, false, false),
                    None,
                    &MaskLuts::default(),
                    stage,
                )
                .unwrap();
            let p_100_on = session
                .render_with_mask_luts(
                    &make_recipe(100.0, true, false),
                    None,
                    &MaskLuts::default(),
                    stage,
                )
                .unwrap();

            let pset_base = affected_rgba(&p_0_off.bytes, &p_0_on.bytes);
            let pset_dehaze = affected_rgba(&p_100_off.bytes, &p_100_on.bytes);
            assert!(
                pset_base.len() >= 500 && pset_base.len() < total_px,
                "preview {stage:?} {depth}: meaningful subset must be selected"
            );
            assert_eq!(
                pset_base, pset_dehaze,
                "preview {stage:?} {depth}: luminance-range mask selection must read base, not composite"
            );

            let p_rest_probe = session
                .render_with_mask_luts(
                    &make_recipe(100.0, false, true),
                    None,
                    &MaskLuts::default(),
                    stage,
                )
                .unwrap();
            let p_full_probe = session
                .render_with_mask_luts(
                    &make_recipe(100.0, true, true),
                    None,
                    &MaskLuts::default(),
                    stage,
                )
                .unwrap();
            let pset_probe_rest = affected_rgba(&p_100_off.bytes, &p_rest_probe.bytes);
            let pset_probe_full = affected_rgba(&p_100_on.bytes, &p_full_probe.bytes);
            assert_eq!(
                pset_probe_rest, pset_probe_full,
                "preview {stage:?} {depth}: luminance-range mask must select the same pixels with curve at rest and at full strength"
            );
        }
    }
}

#[test]
fn a_disabled_or_transparent_mask_layer_changes_nothing() {
    let lut = warm_lut("noop_layer.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let heavy_layer = MaskLayer {
        curves: Some(sample_curves()),
        hsl: Some(sample_hsl()),
        hue: 40.0,
        black_and_white: None,
        point_colours: sample_point_colours(),
        grading: Some(sample_grading()),
        lut: Some(LutRef {
            name: "noop_layer.cube".into(),
            sha256: lut.sha256.clone(),
        }),
        lut_intensity: 1.0,
        looks: Some(sample_looks()),
        vignette: Some(sample_vignette()),
        grain: Some(sample_grain()),
    };

    let base_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        exposure: 0.25,
        contrast: 10.0,
        ..Default::default()
    };

    let mut disabled_mask = full_coverage_mask("dis", "Disabled", heavy_layer.clone());
    disabled_mask.enabled = false;
    let disabled_recipe = AdjustmentRecipe {
        masks: vec![disabled_mask],
        ..base_recipe.clone()
    };

    let mut transparent_mask = full_coverage_mask("trans", "Transparent", heavy_layer);
    transparent_mask.opacity = 0.0;
    let transparent_recipe = AdjustmentRecipe {
        masks: vec![transparent_mask],
        ..base_recipe.clone()
    };

    for (depth, img) in [
        ("8-bit", highlight_image_8(64, 48)),
        ("16-bit", highlight_image_16(64, 48)),
    ] {
        let base_exp =
            apply_recipe_with_mask_luts(&img, &base_recipe, None, &MaskLuts::default(), 1).unwrap();
        let dis_exp =
            apply_recipe_with_mask_luts(&img, &disabled_recipe, None, &MaskLuts::default(), 1)
                .unwrap();
        let trans_exp =
            apply_recipe_with_mask_luts(&img, &transparent_recipe, None, &mask_luts, 1).unwrap();
        assert_eq!(
            base_exp, dis_exp,
            "export {depth}: disabled mask layer must be byte-identical"
        );
        assert_eq!(
            base_exp, trans_exp,
            "export {depth}: opacity-0 mask layer must be byte-identical"
        );

        let session = PreviewSession::new(&img).unwrap();
        for stage in [PreviewStage::Drag, PreviewStage::Settle] {
            let base_p = session
                .render_with_mask_luts(&base_recipe, None, &MaskLuts::default(), stage)
                .unwrap();
            let dis_p = session
                .render_with_mask_luts(&disabled_recipe, None, &MaskLuts::default(), stage)
                .unwrap();
            let trans_p = session
                .render_with_mask_luts(&transparent_recipe, None, &mask_luts, stage)
                .unwrap();
            assert_eq!(
                base_p.bytes, dis_p.bytes,
                "preview {stage:?} {depth}: disabled mask layer must be byte-identical"
            );
            assert_eq!(
                base_p.bytes, trans_p.bytes,
                "preview {stage:?} {depth}: opacity-0 mask layer must be byte-identical"
            );
        }
    }
}

#[test]
#[ignore]
fn benchmark_layered_masks() {
    let (w, h) = (6000u32, 4000u32);
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        let g = ((y * 255) / h) as u8;
        for x in 0..w {
            let r = ((x * 255) / w) as u8;
            let b = (255u8).saturating_sub(r / 2);
            data.extend_from_slice(&[r, g, b]);
        }
    }
    let img = ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data,
    };
    let session = PreviewSession::new(&img).unwrap();

    let lut33 = synthetic_lut_33("bench33.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut33.clone());

    let make_layer = || MaskLayer {
        curves: Some(sample_curves()),
        hsl: Some(sample_hsl()),
        grading: Some(sample_grading()),
        lut: Some(LutRef {
            name: "bench33.cube".into(),
            sha256: lut33.sha256.clone(),
        }),
        lut_intensity: 0.8,
        looks: Some(LookEffects {
            glow_amount: 30.0,
            glow_threshold: 65.0,
            glow_radius: 25.0,
            ..Default::default()
        }),
        ..Default::default()
    };

    println!("\n| Masks | Drag p95 (ms) | Settle p95 (ms) |");
    println!("|---:|---:|---:|");

    for count in [0usize, 1, 4, 8] {
        let masks: Vec<Mask> = (0..count)
            .map(|i| full_coverage_mask(&format!("m{i}"), &format!("Mask {i}"), make_layer()))
            .collect();
        let recipe = AdjustmentRecipe {
            source_sha256: TEST_SOURCE_SHA256.into(),
            masks,
            ..Default::default()
        };

        // Warm-up
        let _ = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
            .unwrap();
        let _ = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
            .unwrap();

        let mut drag_ms = Vec::with_capacity(30);
        for _ in 0..30 {
            let t0 = Instant::now();
            let _ = session
                .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
                .unwrap();
            drag_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        drag_ms.sort_by(|a, b| a.total_cmp(b));

        let mut settle_ms = Vec::with_capacity(30);
        for _ in 0..30 {
            let t0 = Instant::now();
            let _ = session
                .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
                .unwrap();
            settle_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        settle_ms.sort_by(|a, b| a.total_cmp(b));

        let p95_idx = ((30.0f64 * 0.95).ceil() as usize).saturating_sub(1);
        println!(
            "| {count} | {:.2} | {:.2} |",
            drag_ms[p95_idx], settle_ms[p95_idx]
        );
    }

    // Realistic drag: mask 0's grading shadows hue steps by 1 deg every frame so one
    // baked display table is rebuilt per frame (ML-5).
    println!("\n| Masks (dragging mask 0 grading) | Drag p95 (ms) | Settle p95 (ms) |");
    println!("|---:|---:|---:|");

    for count in [1usize, 4, 8] {
        let masks: Vec<Mask> = (0..count)
            .map(|i| full_coverage_mask(&format!("dg_m{i}"), &format!("Mask {i}"), make_layer()))
            .collect();
        let mut recipe = AdjustmentRecipe {
            source_sha256: TEST_SOURCE_SHA256.into(),
            masks,
            ..Default::default()
        };

        // Warm-up
        let _ = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
            .unwrap();
        let _ = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
            .unwrap();

        let mut drag_ms = Vec::with_capacity(30);
        for iter in 0..30 {
            if let Some(ref mut g) = recipe.masks[0].layer.grading {
                g.shadows.hue = (220.0 + (iter + 1) as f32) % 360.0;
            }
            let t0 = Instant::now();
            let _ = session
                .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
                .unwrap();
            drag_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        drag_ms.sort_by(|a, b| a.total_cmp(b));

        let mut settle_ms = Vec::with_capacity(30);
        for iter in 0..30 {
            if let Some(ref mut g) = recipe.masks[0].layer.grading {
                g.shadows.hue = (250.0 + (iter + 1) as f32) % 360.0;
            }
            let t0 = Instant::now();
            let _ = session
                .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
                .unwrap();
            settle_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        settle_ms.sort_by(|a, b| a.total_cmp(b));

        let p95_idx = ((30.0f64 * 0.95).ceil() as usize).saturating_sub(1);
        println!(
            "| {count} | {:.2} | {:.2} |",
            drag_ms[p95_idx], settle_ms[p95_idx]
        );
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[test]
fn a_drag_frame_with_a_layered_mask_comes_from_the_960_proxy() {
    let (w, h) = (6000u32, 4000u32);
    let img = ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data: vec![128u8; (w * h * 3) as usize],
    };
    let session = PreviewSession::new(&img).unwrap();
    // Session still reports the 1280 px drag proxy dimensions.
    assert_eq!(session.drag_dimensions(), (DRAG_MAX_EDGE, 853));

    let layered_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        masks: vec![full_coverage_mask(
            "m_curve",
            "Curve Mask",
            MaskLayer {
                curves: Some(sample_curves()),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    let light_drag = session
        .render(&layered_recipe, None, PreviewStage::Drag)
        .unwrap();
    assert_eq!(
        light_drag.width.max(light_drag.height),
        DRAG_LIGHT_MAX_EDGE,
        "Drag with a layered mask must use the 960 px proxy"
    );

    let mut exposure_only_mask =
        full_coverage_mask("m_curve", "Exposure Only", MaskLayer::default());
    exposure_only_mask.adjustments.exposure = 0.5;
    let unlayered_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        masks: vec![exposure_only_mask],
        ..Default::default()
    };
    let normal_drag = session
        .render(&unlayered_recipe, None, PreviewStage::Drag)
        .unwrap();
    assert_eq!(
        normal_drag.width.max(normal_drag.height),
        DRAG_MAX_EDGE,
        "Drag without any mask layer must keep using the 1280 px proxy"
    );
}

#[test]
fn settle_and_full_are_unchanged_by_the_light_drag_rule() {
    // Baseline SHA-256 hashes captured on main (commit e8b5c42) before ML-5 changes.
    let img = rich_image_8(3000, 2000);
    let session = PreviewSession::new(&img).unwrap();

    let lut = warm_lut("single_warm.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let cases: [(&str, MaskLayer, &str, &str); 3] = [
        (
            "curve_only",
            MaskLayer {
                curves: Some(sample_curves()),
                ..Default::default()
            },
            "f27e4584b6b62c25a0f3bc9b4de719baaad427b97b8fa8b8a00e2babdfd33297",
            "82568e47b05e58f833582ebbe92afd04b2b018225d8ec19d3056100b82980cb9",
        ),
        (
            "grading_only",
            MaskLayer {
                grading: Some(sample_grading()),
                ..Default::default()
            },
            "9260418452c05192011a029d249bb636d682733b4dadff95578f58ac6fb21ed3",
            "53505e4724a78ed593b181f311809de39629aea0d7771ca08466f0cfe1303e86",
        ),
        (
            "lut_only",
            MaskLayer {
                lut: Some(LutRef {
                    name: "single_warm.cube".into(),
                    sha256: lut.sha256.clone(),
                }),
                lut_intensity: 0.75,
                ..Default::default()
            },
            "cdf47f322fa8d7aac4eeca8eb33c6e46cc544f707e44eea3dc34f923acd5a5d4",
            "e39ebe789eed7b3235977bdcd15a7d6926c75c0d736002fd9ec9185c16050806",
        ),
    ];

    for (name, layer, expected_settle, expected_full) in cases {
        let recipe = AdjustmentRecipe {
            source_sha256: TEST_SOURCE_SHA256.into(),
            masks: vec![left_half_mask("m1", name, layer)],
            ..Default::default()
        };
        let settle = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
            .unwrap();
        assert_eq!((settle.width, settle.height), (2560, 1706));
        assert_eq!(
            sha256_hex(&settle.bytes),
            expected_settle,
            "{name}: Settle bytes drifted from main baseline"
        );

        let full = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Full)
            .unwrap();
        assert_eq!((full.width, full.height), (3000, 2000));
        assert_eq!(
            sha256_hex(&full.bytes),
            expected_full,
            "{name}: Full bytes drifted from main baseline"
        );
    }
    assert_eq!(
        session.baked_display_builds(),
        0,
        "single-tool layers must not trigger baking"
    );
}

#[test]
fn a_recipe_without_layers_renders_byte_identically_to_before() {
    // Baseline SHA-256 hashes captured on main (commit e8b5c42) before ML-5 changes.
    let img = rich_image_8(3000, 2000);
    let session = PreviewSession::new(&img).unwrap();

    let no_masks = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        exposure: 0.25,
        contrast: 10.0,
        temperature: 8.0,
        curves: Some(sample_curves()),
        grading: Some(sample_grading()),
        ..Default::default()
    };

    let mut slider_mask = left_half_mask("m_sliders", "Sliders+Detail", MaskLayer::default());
    slider_mask.adjustments = LocalAdjustments {
        exposure: 0.4,
        contrast: 12.0,
        saturation: 15.0,
        ..Default::default()
    };
    slider_mask.detail = LocalDetail {
        clarity: 25.0,
        dehaze: 15.0,
        sharpen_amount: 30.0,
        ..Default::default()
    };
    let sliders_and_detail = AdjustmentRecipe {
        masks: vec![slider_mask],
        ..no_masks.clone()
    };

    let cases = [
        (
            "no_masks",
            &no_masks,
            "13c3b480ba56e68d07e8e373d1ff1d7453629351e40d0894cb9f048d041af2f4",
            "3d2c013ac26b02133a50a688de3e64db2083394061bcf17296b916938a762181",
            "9ba685f5f1e0064a8403111649b02c749cbcd4821a4018a6d70c600d07192f42",
        ),
        (
            "sliders_and_detail",
            &sliders_and_detail,
            "a62609d0e62b60b643b9155b7044ea5aae14184af721160c2a2d287bac04c299",
            "05817ec065f6d044551aca64b5f8c1af1dd7e8afb948daba451aa335b153124c",
            "dd77fb15b9b609c31ce864a5920e579e511cc0ebb9174dff60e2cc8035060453",
        ),
    ];

    for (name, recipe, expected_drag, expected_settle, expected_full) in cases {
        let drag = session
            .render_with_mask_luts(recipe, None, &MaskLuts::default(), PreviewStage::Drag)
            .unwrap();
        assert_eq!((drag.width, drag.height), (1280, 853));
        assert_eq!(
            sha256_hex(&drag.bytes),
            expected_drag,
            "{name}: Drag bytes drifted from main baseline"
        );

        let settle = session
            .render_with_mask_luts(recipe, None, &MaskLuts::default(), PreviewStage::Settle)
            .unwrap();
        assert_eq!((settle.width, settle.height), (2560, 1706));
        assert_eq!(
            sha256_hex(&settle.bytes),
            expected_settle,
            "{name}: Settle bytes drifted from main baseline"
        );

        let full = session
            .render_with_mask_luts(recipe, None, &MaskLuts::default(), PreviewStage::Full)
            .unwrap();
        assert_eq!((full.width, full.height), (3000, 2000));
        assert_eq!(
            sha256_hex(&full.bytes),
            expected_full,
            "{name}: Full bytes drifted from main baseline"
        );
    }
}

fn upscale_rgba_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let sy = ((y as f32 + 0.5) * (sh as f32 / dh as f32) - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy.floor() as u32;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f32;
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) * (sw as f32 / dw as f32) - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx.floor() as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f32;

            let i00 = ((y0 * sw + x0) * 4) as usize;
            let i10 = ((y0 * sw + x1) * 4) as usize;
            let i01 = ((y1 * sw + x0) * 4) as usize;
            let i11 = ((y1 * sw + x1) * 4) as usize;
            let di = ((y * dw + x) * 4) as usize;

            for c in 0..3 {
                let top = src[i00 + c] as f32 * (1.0 - fx) + src[i10 + c] as f32 * fx;
                let bot = src[i01 + c] as f32 * (1.0 - fx) + src[i11 + c] as f32 * fx;
                out[di + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
            out[di + 3] = 255;
        }
    }
    out
}

#[test]
fn light_drag_follows_crop_rotation_and_brushes() {
    // Smooth 1600x1066 gradient so light Drag (960x640 pre-crop) and Settle (1600x1066 pre-crop)
    // differ in resolution while avoiding aliasing from synthetic high-frequency noise.
    let (w, h) = (1600u32, 1066u32);
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        let fy = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let r = (35.0 + fx * 185.0 + fy * 15.0).clamp(0.0, 255.0) as u8;
            let g = (30.0 + fy * 175.0 + fx * 20.0).clamp(0.0, 255.0) as u8;
            let b = (200.0 - fx * 140.0 + fy * 30.0).clamp(0.0, 255.0) as u8;
            data.extend_from_slice(&[r, g, b]);
        }
    }
    let img = ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data,
    };
    let session = PreviewSession::new(&img).unwrap();

    let lut = warm_lut("brush_geom_warm.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let brush_mask = Mask {
        id: "brush_layer".into(),
        name: "Brush Layer".into(),
        kind: MaskKind::Brush,
        invert: false,
        opacity: 1.0,
        enabled: true,
        adjustments: LocalAdjustments::default(),
        detail: LocalDetail::default(),
        layer: MaskLayer {
            curves: Some(sample_curves()),
            grading: Some(sample_grading()),
            lut: Some(LutRef {
                name: "brush_geom_warm.cube".into(),
                sha256: lut.sha256.clone(),
            }),
            lut_intensity: 0.75,
            ..Default::default()
        },
        strokes: vec![Stroke {
            points: vec![[0.25, 0.30], [0.50, 0.50], [0.72, 0.65]],
            radius: 0.14,
            feather: 0.6,
            flow: 1.0,
            erase: false,
        }],
        components: Vec::new(),
    };

    let geom = Geometry {
        crop: Some(NormalizedCrop {
            x: 0.12,
            y: 0.10,
            width: 0.72,
            height: 0.76,
        }),
        straighten: 7.0,
        ..Default::default()
    };

    let base_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        geometry: Some(geom.clone()),
        ..Default::default()
    };
    let recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        geometry: Some(geom),
        masks: vec![brush_mask],
        ..Default::default()
    };

    let drag = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    let settle = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
        .unwrap();
    let settle_base = session
        .render_with_mask_luts(
            &base_recipe,
            None,
            &MaskLuts::default(),
            PreviewStage::Settle,
        )
        .unwrap();

    // Confirm light drag was smaller than Settle and that the brush visibly altered the image.
    assert!(
        drag.width < settle.width && drag.height < settle.height,
        "expected light Drag ({}x{}) to be smaller than Settle ({}x{})",
        drag.width,
        drag.height,
        settle.width,
        settle.height
    );
    assert!(
        max_diff_rgba(&settle.bytes, &settle_base.bytes) > 15,
        "brush layer must visibly change the cropped+rotated frame"
    );

    let upscaled = upscale_rgba_bilinear(
        &drag.bytes,
        drag.width,
        drag.height,
        settle.width,
        settle.height,
    );
    let n = (settle.width * settle.height) as usize;
    let mut sum = 0.0f64;
    for i in 0..n {
        let d: f32 = (0..3)
            .map(|c| (upscaled[i * 4 + c] as f32 - settle.bytes[i * 4 + c] as f32).abs())
            .sum::<f32>()
            / 3.0;
        sum += d as f64;
    }
    let mean_diff = (sum / n as f64) as f32;
    assert!(
        mean_diff <= 1.5,
        "upscaled light Drag vs Settle mean diff {mean_diff:.3} exceeds 1.5"
    );
}

#[test]
fn coverage_overlay_matches_the_frame_size() {
    let img = rich_image_8(3000, 2000);
    let session = PreviewSession::new(&img).unwrap();

    let layered_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        masks: vec![left_half_mask(
            "m_layer",
            "Layered",
            MaskLayer {
                curves: Some(sample_curves()),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    let drag_layered = session
        .render(&layered_recipe, None, PreviewStage::Drag)
        .unwrap();
    let (cw, ch, cov) = session
        .mask_coverage(&layered_recipe, "m_layer", PreviewStage::Drag)
        .unwrap();
    assert_eq!(
        drag_layered.width.max(drag_layered.height),
        DRAG_LIGHT_MAX_EDGE
    );
    assert_eq!((cw, ch), (drag_layered.width, drag_layered.height));
    assert_eq!(cov.len(), (cw * ch) as usize);

    let mut plain_mask = left_half_mask("m_plain", "Plain", MaskLayer::default());
    plain_mask.adjustments.exposure = 0.5;
    let plain_recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        masks: vec![plain_mask],
        ..Default::default()
    };
    let drag_plain = session
        .render(&plain_recipe, None, PreviewStage::Drag)
        .unwrap();
    let (pw, ph, pcov) = session
        .mask_coverage(&plain_recipe, "m_plain", PreviewStage::Drag)
        .unwrap();
    assert_eq!(drag_plain.width.max(drag_plain.height), DRAG_MAX_EDGE);
    assert_eq!((pw, ph), (drag_plain.width, drag_plain.height));
    assert_eq!(pcov.len(), (pw * ph) as usize);
}

#[test]
fn baked_display_colour_is_within_five_levels_of_exact() {
    let curves = ToneCurvesTable::from_recipe(Some(&sample_curves()));
    let grading = CompiledGradingTable::from_recipe(Some(&sample_grading()));
    let lut = warm_lut("bake_accuracy.cube");
    let intensity = 0.8f32;
    let lut_is_unit = lut.is_unit_domain();

    let baked = BakedDisplayColour::build(Some(&curves), Some(&grading), Some(&lut), intensity);
    assert_eq!(baked.size(), 33);

    // 64^3 off-lattice grid: (i + 0.5) / 64 = (2i + 1) / 128, never coinciding with k / 32 = 4k / 128.
    let grid = 64usize;
    let mut max_err = [0.0f32; 3];
    let mut max_pt = [[0.0f32; 3]; 3];
    let mut sum_err = [0.0f64; 3];
    let total = (grid * grid * grid) as f64;

    for bi in 0..grid {
        let b = (bi as f32 + 0.5) / grid as f32;
        for gi in 0..grid {
            let g = (gi as f32 + 0.5) / grid as f32;
            for ri in 0..grid {
                let r = (ri as f32 + 0.5) / grid as f32;
                let exact = eval_display_colour(
                    Some(&curves),
                    Some(&grading),
                    Some(&lut),
                    intensity,
                    lut_is_unit,
                    r,
                    g,
                    b,
                );
                let approx = baked.sample(r, g, b);
                for c in 0..3 {
                    let err = (approx[c] - exact[c]).abs();
                    if err > max_err[c] {
                        max_err[c] = err;
                        max_pt[c] = [r, g, b];
                    }
                    sum_err[c] += err as f64;
                }
            }
        }
    }

    let max_levels = [max_err[0] * 255.0, max_err[1] * 255.0, max_err[2] * 255.0];
    let mean_levels = [
        (sum_err[0] / total) * 255.0,
        (sum_err[1] / total) * 255.0,
        (sum_err[2] / total) * 255.0,
    ];
    println!(
        "baked 33^3 trilinear error (levels / 255): max RGB = [{:.4}, {:.4}, {:.4}], mean RGB = [{:.4}, {:.4}, {:.4}], worst pts = {:?}",
        max_levels[0], max_levels[1], max_levels[2], mean_levels[0], mean_levels[1], mean_levels[2], max_pt
    );

    // Max bound is 5/255 (architect decision in ML-5): in `sample_grading()`, the red delta
    // swings steeply from negative (blue shadows) to positive (orange midtones) around y=0.346;
    // near r=0 (worst point at 33^3 trilinear: [0.0390625, 0.5078125, 0.0546875]),
    // `CompiledGradingTable::apply_table`'s `.clamp(0.0, 1.0)` creates a sharp C0 crease
    // followed by `warm_lut`'s red slope (~1.17), yielding 4.83/255 max error (mean 0.157/255).
    // Export stays exact.
    for c in 0..3 {
        assert!(
            max_err[c] <= 5.0 / 255.0,
            "channel {c}: max error {:.4}/255 exceeds 5/255",
            max_levels[c]
        );
        assert!(
            (sum_err[c] / total) as f32 <= 0.5 / 255.0,
            "channel {c}: mean error {:.4}/255 exceeds 0.5/255",
            mean_levels[c]
        );
    }
}

#[test]
fn a_bake_is_reused_until_its_mask_changes() {
    let img = rich_image_8(320, 240);
    let session = PreviewSession::new(&img).unwrap();

    let lut = warm_lut("cache_reuse.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let baked_layer = MaskLayer {
        curves: Some(sample_curves()),
        grading: Some(sample_grading()),
        lut: Some(LutRef {
            name: "cache_reuse.cube".into(),
            sha256: lut.sha256.clone(),
        }),
        lut_intensity: 0.8,
        ..Default::default()
    };

    let mut recipe = AdjustmentRecipe {
        source_sha256: TEST_SOURCE_SHA256.into(),
        masks: vec![full_coverage_mask("m1", "Mask 1", baked_layer.clone())],
        ..Default::default()
    };

    // Two renders with the same recipe (across Drag and Settle) build only one table.
    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    assert_eq!(session.baked_display_builds(), 1);
    assert_eq!(session.cached_baked_display_count(), 1);

    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Settle)
        .unwrap();
    assert_eq!(session.baked_display_builds(), 1);
    assert_eq!(session.cached_baked_display_count(), 1);

    // Add a second baked mask -> builds only the new mask's table (total = 2).
    recipe
        .masks
        .push(left_half_mask("m2", "Mask 2", baked_layer));
    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    assert_eq!(session.baked_display_builds(), 2);
    assert_eq!(session.cached_baked_display_count(), 2);

    // Changing m2's curve rebuilds only m2's table (total = 3).
    recipe.masks[1].layer.curves = Some(ToneCurves {
        luma: vec![
            CurvePoint::new(0.0, 0.0),
            CurvePoint::new(0.5, 0.65),
            CurvePoint::new(1.0, 1.0),
        ],
        ..Default::default()
    });
    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    assert_eq!(session.baked_display_builds(), 3);
    assert_eq!(session.cached_baked_display_count(), 2);

    // Changing m1's local exposure (not part of BakeKey) rebuilds nothing (still 3).
    recipe.masks[0].adjustments.exposure = 0.6;
    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    assert_eq!(session.baked_display_builds(), 3);
    assert_eq!(session.cached_baked_display_count(), 2);

    // Deleting m1 drops its cached entry.
    recipe.masks.remove(0);
    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    assert_eq!(session.baked_display_builds(), 3);
    assert_eq!(session.cached_baked_display_count(), 1);

    // Deleting the remaining mask clears the cache completely.
    recipe.masks.clear();
    let _ = session
        .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
        .unwrap();
    assert_eq!(session.cached_baked_display_count(), 0);
}

#[test]
fn a_single_display_tool_is_not_baked() {
    let lut = warm_lut("single_no_bake.cube");
    let mut mask_luts = MaskLuts::new();
    mask_luts.insert_lut(lut.clone());

    let single_layers = [
        (
            "curve_only",
            MaskLayer {
                curves: Some(sample_curves()),
                ..Default::default()
            },
        ),
        (
            "grading_only",
            MaskLayer {
                grading: Some(sample_grading()),
                ..Default::default()
            },
        ),
        (
            "lut_only",
            MaskLayer {
                lut: Some(LutRef {
                    name: "single_no_bake.cube".into(),
                    sha256: lut.sha256.clone(),
                }),
                lut_intensity: 0.9,
                ..Default::default()
            },
        ),
    ];

    let img = rich_image_8(128, 96);
    let session = PreviewSession::new(&img).unwrap();

    for (name, layer) in single_layers {
        let recipe = AdjustmentRecipe {
            source_sha256: TEST_SOURCE_SHA256.into(),
            masks: vec![full_coverage_mask("m1", name, layer)],
            ..Default::default()
        };
        let compiled_masks = CompiledMasks::compile(&recipe.masks, None, 128, 96, 1).unwrap();
        let always_bake = |m: &Mask| {
            let curves = m
                .layer
                .curves
                .as_ref()
                .map(|c| ToneCurvesTable::from_recipe(Some(c)));
            let grading = m
                .layer
                .grading
                .as_ref()
                .map(|g| CompiledGradingTable::from_recipe(Some(g)));
            let mlut = m.layer.lut.as_ref().and_then(|l| mask_luts.get(&l.sha256));
            Some(Arc::new(BakedDisplayColour::build(
                curves.as_ref(),
                grading.as_ref(),
                mlut,
                m.layer.lut_intensity,
            )))
        };
        let compiled = CompiledLayers::compile(
            &recipe,
            compiled_masks.as_ref(),
            &mask_luts,
            128,
            96,
            Some(&always_bake),
        )
        .unwrap()
        .expect("layer must compile");
        assert!(
            compiled.layers[0].baked_display.is_none(),
            "{name}: single display tool must have baked_display == None"
        );

        let _ = session
            .render_with_mask_luts(&recipe, None, &mask_luts, PreviewStage::Drag)
            .unwrap();
    }

    assert_eq!(session.baked_display_builds(), 0);
    assert_eq!(session.cached_baked_display_count(), 0);
}
