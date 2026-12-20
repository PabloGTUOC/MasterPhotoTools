//! Integration tests for mask layers, local brightness, local noise reduction and sharpening (ML-1).

use phototools_core::jobs::InMemoryProgress;
use phototools_core::tools::Tool;
use rollchrome_core::media::edit::{
    apply_recipe, AdjustmentRecipe, BlackAndWhite, ColorGrading, ColorWheel, CompiledMasks,
    CurvePoint, Detail, FilmGrain, HslAdjustments, HslBand, ImageBuffer, LocalAdjustments,
    LocalDetail, LookEffects, Lut, LutRef, Mask, MaskKind, MaskLayer, PointColour, PreviewSession,
    PreviewStage, ToneCurves, Vignette,
};
use rollchrome_core::tools::bulk_edit::{recipe_sha256, BulkEditParams, BulkEditTool};
use rollchrome_core::tools::edit::{load_recipe, save_recipe, CURRENT_RECIPE_VERSION};
use rollchrome_core::tools::presets::{load_preset, save_preset};
use sha2::{Digest, Sha256};

/// Generated on `main` at commit `9a31efc` before any ML-1 code changes.
const EXPECTED_V3_SHA256_8BIT: &str =
    "9e3cae7a9b01d77cbe9cbb31a6213a61d6d77fd6eec047b1eba24031eb5ce2af";
/// Generated on `main` at commit `9a31efc` before any ML-1 code changes.
const EXPECTED_V3_SHA256_16BIT: &str =
    "c6fa165f1b32ef54b8d5019329154e79c0906465ff78b2b58a49fc8a2721b2a1";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_image(buf: &ImageBuffer) -> String {
    let mut hasher = Sha256::new();
    match buf {
        ImageBuffer::Rgb8 { data, .. } => hasher.update(data),
        ImageBuffer::Rgb16 { data, .. } => {
            for &sample in data {
                hasher.update(sample.to_le_bytes());
            }
        }
    }
    hex(&hasher.finalize())
}

fn v3_test_lut() -> Lut {
    let mut cube = String::from("TITLE \"V3Regression\"\nLUT_3D_SIZE 3\n");
    for b in 0..3 {
        for g in 0..3 {
            for r in 0..3 {
                let rf = r as f32 / 2.0;
                let gf = g as f32 / 2.0;
                let bf = b as f32 / 2.0;
                let ro = (rf * 0.94 + 0.04 + 0.02 * (1.0 - bf)).clamp(0.0, 1.0);
                let go = (gf * 0.96 + 0.02).clamp(0.0, 1.0);
                let bo = (bf * 0.92 + 0.03 + 0.04 * rf).clamp(0.0, 1.0);
                cube.push_str(&format!("{ro:.6} {go:.6} {bo:.6}\n"));
            }
        }
    }
    Lut::from_cube("v3_regression.cube", cube.as_bytes()).unwrap()
}

fn rich_image_8(w: u32, h: u32) -> ImageBuffer {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let checker = if ((x / 4) + (y / 4)) % 2 == 0 { 18 } else { 0 };
            let r = (((x * 255) / w.max(1)) + checker).min(255) as u8;
            let g = (((y * 255) / h.max(1)) + (x * 13 + y * 7) % 29).min(255) as u8;
            let b = (((255 - (x * 255) / w.max(1)) + (y * 11) % 37) % 256) as u8;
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
            let checker = if ((x / 4) + (y / 4)) % 2 == 0 {
                4800u32
            } else {
                0
            };
            let r =
                (((x * 60000) / w.max(1)) + checker + (x * 137 + y * 53) % 700).min(65535) as u16;
            let g = (((y * 60000) / h.max(1)) + (x * 211 + y * 97) % 5000).min(65535) as u16;
            let b = ((62000u32.saturating_sub((x * 58000) / w.max(1))) + (x * 71 + y * 193) % 3500)
                .min(65535) as u16;
            data.extend_from_slice(&[r, g, b]);
        }
    }
    ImageBuffer::Rgb16 {
        width: w,
        height: h,
        data,
    }
}

fn noisy_image_8(w: u32, h: u32) -> ImageBuffer {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next_u8 = || -> i32 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 56) as i32) - 128
    };
    for y in 0..h {
        for x in 0..w {
            let base = if x < w / 2 { 110i32 } else { 155i32 } + (y as i32 / 4);
            let luma_n = next_u8() / 4;
            let r = (base + luma_n + next_u8() / 5).clamp(0, 255) as u8;
            let g = (base + luma_n + next_u8() / 5).clamp(0, 255) as u8;
            let b = (base + luma_n + next_u8() / 5).clamp(0, 255) as u8;
            data.extend_from_slice(&[r, g, b]);
        }
    }
    ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data,
    }
}

fn v3_regression_recipe(lut_sha256: &str) -> AdjustmentRecipe {
    let json = serde_json::json!({
        "version": 3,
        "source_sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "exposure": 0.15,
        "temperature": 6.0,
        "tint": -4.0,
        "highlights": -10.0,
        "shadows": 12.0,
        "contrast": 8.0,
        "saturation": 5.0,
        "vibrance": 10.0,
        "lut": {
            "name": "v3_regression.cube",
            "sha256": lut_sha256
        },
        "lut_intensity": 0.75,
        "whites": 4.0,
        "blacks": -3.0,
        "brightness": 5.0,
        "hue": 0.0,
        "curves": {
            "luma": [
                {"x": 0.0, "y": 0.0},
                {"x": 0.25, "y": 0.20},
                {"x": 0.75, "y": 0.82},
                {"x": 1.0, "y": 1.0}
            ],
            "red": [
                {"x": 0.0, "y": 0.0},
                {"x": 0.5, "y": 0.55},
                {"x": 1.0, "y": 1.0}
            ]
        },
        "hsl": {
            "red": {"hue": 12.0, "saturation": 18.0, "luminance": -8.0},
            "blue": {"hue": -15.0, "saturation": 25.0, "luminance": 10.0}
        },
        "grading": {
            "shadows": {"hue": 220.0, "saturation": 0.25, "luminance": -0.05},
            "midtones": {"hue": 35.0, "saturation": 0.10, "luminance": 0.02},
            "highlights": {"hue": 45.0, "saturation": 0.20, "luminance": 0.04},
            "global": {"hue": 0.0, "saturation": 0.0, "luminance": 0.0},
            "blending": 60.0,
            "balance": 10.0
        },
        "detail": {
            "sharpen_amount": 15.0,
            "sharpen_radius": 1.0,
            "sharpen_masking": 0.0,
            "noise_luminance": 0.0,
            "noise_colour": 0.0,
            "hot_pixels": false,
            "clarity": 10.0,
            "texture": 5.0,
            "dehaze": 4.0
        },
        "masks": [
            {
                "id": "m_linear",
                "name": "Linear",
                "kind": {"type": "linear", "start": [0.1, 0.1], "end": [0.9, 0.6]},
                "invert": false,
                "opacity": 0.9,
                "enabled": true,
                "adjustments": {
                    "exposure": 0.45,
                    "contrast": 18.0,
                    "highlights": -25.0,
                    "shadows": 22.0
                },
                "detail": {
                    "clarity": 24.0,
                    "sharpness": 30.0
                }
            },
            {
                "id": "m_radial",
                "name": "Radial",
                "kind": {
                    "type": "radial",
                    "center": [0.5, 0.5],
                    "radius_x": 0.35,
                    "radius_y": 0.25,
                    "angle": 15.0,
                    "feather": 0.4
                },
                "invert": false,
                "opacity": 0.85,
                "enabled": true,
                "adjustments": {
                    "whites": 15.0,
                    "blacks": -18.0,
                    "temperature": 20.0
                },
                "detail": {
                    "texture": 28.0
                }
            },
            {
                "id": "m_brush",
                "name": "Brush",
                "kind": {"type": "brush"},
                "invert": false,
                "opacity": 0.8,
                "enabled": true,
                "adjustments": {
                    "tint": -16.0,
                    "saturation": 22.0
                },
                "detail": {
                    "dehaze": 20.0
                },
                "strokes": [
                    {
                        "points": [[0.2, 0.2], [0.5, 0.5], [0.8, 0.7]],
                        "radius": 0.12,
                        "feather": 0.5,
                        "flow": 0.9,
                        "erase": false
                    }
                ]
            },
            {
                "id": "m_luma",
                "name": "Luminance",
                "kind": {"type": "luminance_range", "low": 0.3, "high": 0.85, "feather": 0.15},
                "invert": false,
                "opacity": 0.75,
                "enabled": true,
                "adjustments": {
                    "vibrance": 30.0
                },
                "detail": {
                    "sharpness": 15.0
                }
            }
        ]
    });
    serde_json::from_value(json).unwrap()
}

fn full_coverage_mask(
    adjustments: LocalAdjustments,
    detail: LocalDetail,
    layer: MaskLayer,
) -> Mask {
    Mask {
        id: "full".into(),
        name: "Full".into(),
        kind: MaskKind::Linear {
            start: [0.0, 2.0],
            end: [0.0, 3.0],
        },
        invert: false,
        opacity: 1.0,
        enabled: true,
        adjustments,
        detail,
        layer,
        strokes: Vec::new(),
        components: Vec::new(),
    }
}

fn left_half_mask(adjustments: LocalAdjustments, detail: LocalDetail) -> Mask {
    Mask {
        id: "left".into(),
        name: "Left Half".into(),
        kind: MaskKind::Linear {
            start: [0.5, 0.0],
            end: [0.50001, 0.0],
        },
        invert: false,
        opacity: 1.0,
        enabled: true,
        adjustments,
        detail,
        layer: MaskLayer::default(),
        strokes: Vec::new(),
        components: Vec::new(),
    }
}

fn populated_layer() -> MaskLayer {
    MaskLayer {
        curves: Some(ToneCurves {
            luma: vec![
                CurvePoint::new(0.0, 0.0),
                CurvePoint::new(0.5, 0.62),
                CurvePoint::new(1.0, 1.0),
            ],
            red: vec![
                CurvePoint::new(0.0, 0.0),
                CurvePoint::new(0.5, 0.45),
                CurvePoint::new(1.0, 1.0),
            ],
            ..Default::default()
        }),
        hsl: Some(HslAdjustments {
            red: HslBand {
                hue: 14.0,
                saturation: 22.0,
                luminance: -9.0,
            },
            ..Default::default()
        }),
        hue: 27.5,
        black_and_white: Some(BlackAndWhite {
            red: 30.0,
            blue: -20.0,
            ..Default::default()
        }),
        point_colours: vec![PointColour {
            hue: 120.0,
            chroma: 0.14,
            lightness: 0.55,
            range: 40.0,
            hue_shift: 12.0,
            saturation: -15.0,
            luminance: 8.0,
        }],
        grading: Some(ColorGrading {
            shadows: ColorWheel {
                hue: 210.0,
                saturation: 0.3,
                luminance: -0.1,
            },
            blending: 65.0,
            balance: -12.0,
            ..Default::default()
        }),
        lut: Some(LutRef {
            name: "kodak.cube".into(),
            sha256: "a".repeat(64),
        }),
        lut_intensity: 0.65,
        looks: Some(LookEffects {
            glow_amount: 35.0,
            halation_amount: 20.0,
            tone_mapper: Some("aces".into()),
            ..Default::default()
        }),
        vignette: Some(Vignette {
            amount: -30.0,
            midpoint: 45.0,
            roundness: 10.0,
            feather: 60.0,
        }),
        grain: Some(FilmGrain {
            amount: 25.0,
            size: 40.0,
            roughness: 55.0,
        }),
    }
}

fn max_abs_diff(a: &[u8], b: &[u8]) -> i32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| (x as i32 - y as i32).abs())
        .max()
        .unwrap_or(0)
}

#[test]
fn a_v3_recipe_renders_the_same_bytes_after_the_model_change() {
    let lut = v3_test_lut();
    let recipe = v3_regression_recipe(&lut.sha256);

    let img8 = rich_image_8(64, 48);
    let out8 = apply_recipe(&img8, &recipe, Some(&lut)).unwrap();
    let sha8 = sha256_image(&out8);
    assert_eq!(
        sha8, EXPECTED_V3_SHA256_8BIT,
        "8-bit render of v3 recipe must be byte-identical to main (9a31efc)"
    );

    let img16 = rich_image_16(64, 48);
    let out16 = apply_recipe(&img16, &recipe, Some(&lut)).unwrap();
    let sha16 = sha256_image(&out16);
    assert_eq!(
        sha16, EXPECTED_V3_SHA256_16BIT,
        "16-bit render of v3 recipe must be byte-identical to main (9a31efc)"
    );
}

#[test]
fn a_v3_sidecar_loads_unchanged_and_is_saved_back_at_version_4() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("photo.jpg");
    image::RgbImage::from_pixel(16, 16, image::Rgb([120, 120, 120]))
        .save(&img_path)
        .unwrap();
    let sidecar = rollchrome_core::tools::edit::sidecar_path(&img_path);

    let v3_json = serde_json::json!({
        "version": 3,
        "source_sha256": "deadbeef",
        "exposure": 0.4,
        "temperature": -12.0,
        "tint": 5.0,
        "highlights": -20.0,
        "shadows": 15.0,
        "contrast": 10.0,
        "saturation": 8.0,
        "vibrance": 12.0,
        "lut": null,
        "lut_intensity": 1.0,
        "masks": [
            {
                "id": "sky",
                "name": "Sky",
                "kind": {"type": "linear", "start": [0.5, 0.0], "end": [0.5, 0.5]},
                "invert": false,
                "opacity": 0.8,
                "enabled": true,
                "adjustments": {
                    "exposure": -0.6,
                    "contrast": 12.0
                },
                "detail": {
                    "clarity": 18.0,
                    "sharpness": 25.0
                }
            }
        ]
    });
    std::fs::write(&sidecar, v3_json.to_string()).unwrap();

    let loaded = load_recipe(&sidecar).expect("v3 sidecar must load");
    assert_eq!(loaded.version, 3);
    assert_eq!(loaded.exposure, 0.4);
    assert_eq!(loaded.masks.len(), 1);
    assert_eq!(loaded.masks[0].adjustments.exposure, -0.6);
    assert_eq!(loaded.masks[0].adjustments.brightness, 0.0);
    assert_eq!(loaded.masks[0].detail.clarity, 18.0);
    assert_eq!(loaded.masks[0].detail.sharpness, 25.0);
    assert_eq!(loaded.masks[0].detail.noise_luminance, 0.0);
    assert!(loaded.masks[0].layer.is_identity());
    assert_eq!(loaded.masks[0].layer.lut_intensity, 1.0);

    save_recipe(&img_path, &loaded).expect("re-saving v3 sidecar must succeed");
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    assert_eq!(raw["version"], 4);
    assert_eq!(CURRENT_RECIPE_VERSION, 4);

    let reloaded = load_recipe(&sidecar).expect("saved v4 sidecar must load");
    assert_eq!(reloaded.version, 4);
    assert_eq!(reloaded.exposure, loaded.exposure);
    assert_eq!(reloaded.masks, loaded.masks);
}

#[test]
fn an_absent_layer_is_not_written_to_the_sidecar() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("clean.jpg");
    image::RgbImage::from_pixel(16, 16, image::Rgb([100, 100, 100]))
        .save(&img_path)
        .unwrap();

    let plain_mask = full_coverage_mask(
        LocalAdjustments {
            exposure: 0.5,
            ..Default::default()
        },
        LocalDetail::default(),
        MaskLayer::default(),
    );
    let legacy_detail_mask = Mask {
        id: "legacy_det".into(),
        ..full_coverage_mask(
            LocalAdjustments::default(),
            LocalDetail {
                clarity: 15.0,
                ..Default::default()
            },
            MaskLayer::default(),
        )
    };

    let recipe = AdjustmentRecipe {
        masks: vec![plain_mask, legacy_detail_mask],
        ..Default::default()
    };
    let sidecar = save_recipe(&img_path, &recipe).unwrap();
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sidecar).unwrap()).unwrap();
    let masks = raw["masks"].as_array().unwrap();
    assert_eq!(masks.len(), 2);

    // Mask 0: no layer key, no detail key at all.
    let m0 = masks[0].as_object().unwrap();
    assert!(
        !m0.contains_key("layer"),
        "absent layer must not be written: {m0:?}"
    );
    assert!(
        !m0.contains_key("detail"),
        "zero detail must not be written: {m0:?}"
    );

    // Mask 1: no layer key, and legacy detail has none of the six new keys.
    let m1 = masks[1].as_object().unwrap();
    assert!(
        !m1.contains_key("layer"),
        "absent layer must not be written: {m1:?}"
    );
    let det = m1["detail"].as_object().unwrap();
    for key in [
        "noise_luminance",
        "noise_colour",
        "sharpen_amount",
        "sharpen_radius",
        "sharpen_masking",
        "hot_pixels",
    ] {
        assert!(
            !det.contains_key(key),
            "default new detail key '{key}' must not be written: {det:?}"
        );
    }
}

#[test]
fn every_layer_field_round_trips_through_a_sidecar() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("layer_rt.jpg");
    image::RgbImage::from_pixel(16, 16, image::Rgb([110, 110, 110]))
        .save(&img_path)
        .unwrap();

    let layer = populated_layer();
    let recipe = AdjustmentRecipe {
        masks: vec![full_coverage_mask(
            LocalAdjustments::default(),
            LocalDetail::default(),
            layer.clone(),
        )],
        ..Default::default()
    };

    let sidecar = save_recipe(&img_path, &recipe).unwrap();
    let loaded = load_recipe(&sidecar).unwrap();
    assert_eq!(loaded.version, 4);
    assert_eq!(loaded.masks.len(), 1);
    assert_eq!(loaded.masks[0].layer, layer);
}

#[test]
fn each_layer_field_alone_makes_a_mask_active() {
    let base = full_coverage_mask(
        LocalAdjustments::default(),
        LocalDetail::default(),
        MaskLayer::default(),
    );
    assert!(base.is_identity(), "base empty mask must be identity");

    let cases: Vec<(&str, MaskLayer)> = vec![
        (
            "curves",
            MaskLayer {
                curves: Some(ToneCurves {
                    luma: vec![
                        CurvePoint::new(0.0, 0.0),
                        CurvePoint::new(0.5, 0.6),
                        CurvePoint::new(1.0, 1.0),
                    ],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "hsl",
            MaskLayer {
                hsl: Some(HslAdjustments {
                    green: HslBand {
                        hue: 10.0,
                        saturation: 0.0,
                        luminance: 0.0,
                    },
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "hue",
            MaskLayer {
                hue: -18.0,
                ..Default::default()
            },
        ),
        (
            "black_and_white",
            MaskLayer {
                black_and_white: Some(BlackAndWhite::default()),
                ..Default::default()
            },
        ),
        (
            "point_colours",
            MaskLayer {
                point_colours: vec![PointColour {
                    hue: 45.0,
                    chroma: 0.15,
                    lightness: 0.6,
                    range: 50.0,
                    hue_shift: 12.0,
                    saturation: 0.0,
                    luminance: 0.0,
                }],
                ..Default::default()
            },
        ),
        (
            "grading",
            MaskLayer {
                grading: Some(ColorGrading {
                    highlights: ColorWheel {
                        hue: 40.0,
                        saturation: 0.25,
                        luminance: 0.0,
                    },
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "lut_default_intensity",
            MaskLayer {
                lut: Some(LutRef {
                    name: "stock.cube".into(),
                    sha256: "b".repeat(64),
                }),
                ..Default::default()
            },
        ),
        (
            "lut_partial_intensity",
            MaskLayer {
                lut: Some(LutRef {
                    name: "stock.cube".into(),
                    sha256: "b".repeat(64),
                }),
                lut_intensity: 0.4,
                ..Default::default()
            },
        ),
        (
            "looks",
            MaskLayer {
                looks: Some(LookEffects {
                    glow_amount: 25.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "vignette",
            MaskLayer {
                vignette: Some(Vignette {
                    amount: -20.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
        (
            "grain",
            MaskLayer {
                grain: Some(FilmGrain {
                    amount: 15.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    ];

    for (name, layer) in cases {
        assert!(
            !layer.is_identity(),
            "layer with only '{name}' must not be identity"
        );
        let m = full_coverage_mask(LocalAdjustments::default(), LocalDetail::default(), layer);
        assert!(
            !m.is_identity(),
            "mask with only layer '{name}' must not be identity"
        );
        let compiled = CompiledMasks::compile(&[m], None, 32, 32, 1).unwrap();
        assert!(
            compiled.is_some(),
            "mask with only layer '{name}' must compile as active"
        );
    }
}

#[test]
fn a_layer_at_rest_leaves_the_mask_identity() {
    let at_rest = MaskLayer {
        curves: Some(ToneCurves {
            luma: vec![CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0)],
            red: Vec::new(),
            green: Vec::new(),
            blue: Vec::new(),
        }),
        hsl: Some(HslAdjustments::default()),
        hue: 0.0,
        black_and_white: None,
        point_colours: Vec::new(),
        grading: Some(ColorGrading::default()),
        lut: Some(LutRef {
            name: "ignored_at_zero.cube".into(),
            sha256: "c".repeat(64),
        }),
        lut_intensity: 0.0,
        looks: Some(LookEffects::default()),
        vignette: Some(Vignette {
            amount: 0.0,
            ..Default::default()
        }),
        grain: Some(FilmGrain {
            amount: 0.0,
            ..Default::default()
        }),
    };

    assert!(at_rest.is_identity(), "at-rest layer must be identity");
    let m = full_coverage_mask(LocalAdjustments::default(), LocalDetail::default(), at_rest);
    assert!(m.is_identity(), "mask with at-rest layer must be identity");
    assert!(
        CompiledMasks::compile(&[m], None, 32, 32, 1)
            .unwrap()
            .is_none(),
        "mask with at-rest layer must compile to None"
    );
}

#[test]
fn masks_with_layers_are_never_saved_into_a_preset_or_applied_by_batch() {
    let dir = tempfile::tempdir().unwrap();
    let presets_dir = dir.path().join("presets");
    let lut_dir = dir.path().join("luts");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&lut_dir).unwrap();

    let img_path = dir.path().join("shot.jpg");
    image::RgbImage::from_pixel(32, 32, image::Rgb([128, 100, 90]))
        .save(&img_path)
        .unwrap();

    let plain = AdjustmentRecipe {
        exposure: 0.45,
        ..Default::default()
    };
    let with_layered_mask = AdjustmentRecipe {
        masks: vec![full_coverage_mask(
            LocalAdjustments {
                exposure: 1.0,
                brightness: 30.0,
                ..Default::default()
            },
            LocalDetail {
                noise_luminance: 40.0,
                ..Default::default()
            },
            populated_layer(),
        )],
        ..plain.clone()
    };

    // Presets drop masks (and therefore their layers).
    save_preset(&presets_dir, "layered_check", &with_layered_mask, false).unwrap();
    let loaded_preset = load_preset(&presets_dir, "layered_check").unwrap();
    assert!(
        loaded_preset.masks.is_empty(),
        "a preset must never save masks or their layers"
    );
    assert_eq!(loaded_preset.exposure, 0.45);

    // Batch locks identically and strips masks/layers during plan and apply.
    assert_eq!(recipe_sha256(&with_layered_mask), recipe_sha256(&plain));

    let params = BulkEditParams::new(
        vec![img_path.clone()],
        with_layered_mask,
        lut_dir.clone(),
        out_dir.clone(),
    );
    let plan = BulkEditTool.plan(&params).unwrap().data;
    assert_eq!(plan.actions.len(), 1);
    assert!(
        plan.actions[0].recipe.masks.is_empty(),
        "planned batch action must carry no masks"
    );

    let summary = BulkEditTool
        .apply(plan, &InMemoryProgress::new())
        .unwrap()
        .data;
    assert_eq!(summary.written.len(), 1);
    assert!(summary.failures.is_empty());

    // Output must match applying the plain recipe without masks.
    let out_plain_dir = dir.path().join("out_plain");
    let plain_params = BulkEditParams::new(vec![img_path], plain, lut_dir, out_plain_dir);
    let plain_plan = BulkEditTool.plan(&plain_params).unwrap().data;
    let plain_summary = BulkEditTool
        .apply(plain_plan, &InMemoryProgress::new())
        .unwrap()
        .data;
    assert_eq!(
        std::fs::read(&summary.written[0]).unwrap(),
        std::fs::read(&plain_summary.written[0]).unwrap(),
        "batch output must ignore masks and layers"
    );
}

#[test]
fn local_brightness_at_full_coverage_equals_global_brightness() {
    let img = rich_image_8(64, 48);
    let session = PreviewSession::new(&img).unwrap();
    let base_exp = apply_recipe(&img, &AdjustmentRecipe::default(), None).unwrap();
    let base_prev = session
        .render(&AdjustmentRecipe::default(), None, PreviewStage::Drag)
        .unwrap();

    for brightness in [45.0f32, -35.0f32] {
        let recipe_global = AdjustmentRecipe {
            brightness,
            ..Default::default()
        };
        let recipe_local = AdjustmentRecipe {
            masks: vec![full_coverage_mask(
                LocalAdjustments {
                    brightness,
                    ..Default::default()
                },
                LocalDetail::default(),
                MaskLayer::default(),
            )],
            ..Default::default()
        };

        let exp_global = apply_recipe(&img, &recipe_global, None).unwrap();
        let exp_local = apply_recipe(&img, &recipe_local, None).unwrap();
        assert_ne!(
            exp_global.as_rgb8().unwrap(),
            base_exp.as_rgb8().unwrap(),
            "brightness {brightness} must change export pixels"
        );
        let exp_diff = max_abs_diff(exp_global.as_rgb8().unwrap(), exp_local.as_rgb8().unwrap());
        assert!(
            exp_diff <= 1,
            "export: local brightness {brightness} must equal global within 1 level (got {exp_diff})"
        );

        let prev_global = session
            .render(&recipe_global, None, PreviewStage::Drag)
            .unwrap();
        let prev_local = session
            .render(&recipe_local, None, PreviewStage::Drag)
            .unwrap();
        assert_ne!(
            prev_global.bytes, base_prev.bytes,
            "brightness {brightness} must change preview pixels"
        );
        let prev_diff = max_abs_diff(&prev_global.bytes, &prev_local.bytes);
        assert!(
            prev_diff <= 1,
            "preview: local brightness {brightness} must equal global within 1 level (got {prev_diff})"
        );
    }
}

#[test]
fn local_brightness_acts_only_where_the_mask_covers() {
    let img = rich_image_8(64, 48);
    let session = PreviewSession::new(&img).unwrap();

    let recipe_plain = AdjustmentRecipe::default();
    let recipe_masked = AdjustmentRecipe {
        masks: vec![left_half_mask(
            LocalAdjustments {
                brightness: 55.0,
                ..Default::default()
            },
            LocalDetail::default(),
        )],
        ..Default::default()
    };

    // Export
    let exp_plain = apply_recipe(&img, &recipe_plain, None).unwrap();
    let exp_masked = apply_recipe(&img, &recipe_masked, None).unwrap();
    let p_bytes = exp_plain.as_rgb8().unwrap();
    let m_bytes = exp_masked.as_rgb8().unwrap();
    let mut exp_covered_changed = 0usize;
    for y in 0..48usize {
        for x in 0..64usize {
            let idx = (y * 64 + x) * 3;
            let same = p_bytes[idx..idx + 3] == m_bytes[idx..idx + 3];
            if x < 30 && !same {
                exp_covered_changed += 1;
            } else if x > 34 {
                assert!(
                    same,
                    "export: uncovered pixel ({x},{y}) must be byte-identical"
                );
            }
        }
    }
    assert!(
        exp_covered_changed > 500,
        "export: local brightness must change covered pixels (got {exp_covered_changed})"
    );

    // Preview
    let prev_plain = session
        .render(&recipe_plain, None, PreviewStage::Drag)
        .unwrap();
    let prev_masked = session
        .render(&recipe_masked, None, PreviewStage::Drag)
        .unwrap();
    let mut prev_covered_changed = 0usize;
    for y in 0..48usize {
        for x in 0..64usize {
            let idx = (y * 64 + x) * 4;
            let same = prev_plain.bytes[idx..idx + 4] == prev_masked.bytes[idx..idx + 4];
            if x < 30 && !same {
                prev_covered_changed += 1;
            } else if x > 34 {
                assert!(
                    same,
                    "preview: uncovered pixel ({x},{y}) must be byte-identical"
                );
            }
        }
    }
    assert!(
        prev_covered_changed > 500,
        "preview: local brightness must change covered pixels (got {prev_covered_changed})"
    );
}

#[test]
fn full_coverage_local_noise_reduction_equals_global_noise_reduction() {
    let img = noisy_image_8(64, 64);
    let session = PreviewSession::new(&img).unwrap();
    let base_exp = apply_recipe(&img, &AdjustmentRecipe::default(), None).unwrap();

    for (luma, colour) in [(60.0f32, 0.0f32), (0.0f32, 70.0f32), (50.0f32, 60.0f32)] {
        let recipe_global = AdjustmentRecipe {
            detail: Some(Detail {
                noise_luminance: luma,
                noise_colour: colour,
                ..Default::default()
            }),
            ..Default::default()
        };
        let recipe_local = AdjustmentRecipe {
            masks: vec![full_coverage_mask(
                LocalAdjustments::default(),
                LocalDetail {
                    noise_luminance: luma,
                    noise_colour: colour,
                    ..Default::default()
                },
                MaskLayer::default(),
            )],
            ..Default::default()
        };

        let exp_global = apply_recipe(&img, &recipe_global, None).unwrap();
        let exp_local = apply_recipe(&img, &recipe_local, None).unwrap();
        assert_ne!(
            exp_global.as_rgb8().unwrap(),
            base_exp.as_rgb8().unwrap(),
            "noise reduction ({luma}, {colour}) must visibly alter noisy test image"
        );
        let exp_diff = max_abs_diff(exp_global.as_rgb8().unwrap(), exp_local.as_rgb8().unwrap());
        assert!(
            exp_diff <= 1,
            "export: local NR ({luma}, {colour}) must equal global within 1 level (got {exp_diff})"
        );

        let prev_global = session
            .render(&recipe_global, None, PreviewStage::Drag)
            .unwrap();
        let prev_local = session
            .render(&recipe_local, None, PreviewStage::Drag)
            .unwrap();
        let prev_diff = max_abs_diff(&prev_global.bytes, &prev_local.bytes);
        assert!(
            prev_diff <= 1,
            "preview: local NR ({luma}, {colour}) must equal global within 1 level (got {prev_diff})"
        );
    }
}

#[test]
fn local_sharpen_amount_and_legacy_sharpness_add() {
    let img = rich_image_8(64, 64);
    let session = PreviewSession::new(&img).unwrap();

    // Global 30 + legacy sharpness 20 (* 1.5 = 30) + sharpen_amount 15 = 75.
    let recipe_sum = AdjustmentRecipe {
        detail: Some(Detail {
            sharpen_amount: 75.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let recipe_split = AdjustmentRecipe {
        detail: Some(Detail {
            sharpen_amount: 30.0,
            ..Default::default()
        }),
        masks: vec![full_coverage_mask(
            LocalAdjustments::default(),
            LocalDetail {
                sharpness: 20.0,
                sharpen_amount: 15.0,
                ..Default::default()
            },
            MaskLayer::default(),
        )],
        ..Default::default()
    };
    let recipe_global_only = AdjustmentRecipe {
        detail: Some(Detail {
            sharpen_amount: 30.0,
            ..Default::default()
        }),
        ..Default::default()
    };

    let exp_sum = apply_recipe(&img, &recipe_sum, None).unwrap();
    let exp_split = apply_recipe(&img, &recipe_split, None).unwrap();
    let exp_only = apply_recipe(&img, &recipe_global_only, None).unwrap();
    assert!(
        max_abs_diff(exp_sum.as_rgb8().unwrap(), exp_only.as_rgb8().unwrap()) > 5,
        "sharpen_amount 75 must differ noticeably from 30 on the test image"
    );
    let exp_diff = max_abs_diff(exp_sum.as_rgb8().unwrap(), exp_split.as_rgb8().unwrap());
    assert!(
        exp_diff <= 1,
        "export: global 30 + sharpness 20 + sharpen_amount 15 must equal global 75 within 1 level (got {exp_diff})"
    );

    let prev_sum = session
        .render(&recipe_sum, None, PreviewStage::Drag)
        .unwrap();
    let prev_split = session
        .render(&recipe_split, None, PreviewStage::Drag)
        .unwrap();
    let prev_diff = max_abs_diff(&prev_sum.bytes, &prev_split.bytes);
    assert!(
        prev_diff <= 1,
        "preview: global 30 + sharpness 20 + sharpen_amount 15 must equal global 75 within 1 level (got {prev_diff})"
    );
}

#[test]
fn a_local_sharpen_radius_replaces_the_global_one_inside_the_mask() {
    let img = rich_image_8(64, 64);
    let session = PreviewSession::new(&img).unwrap();

    let recipe_global_wide = AdjustmentRecipe {
        detail: Some(Detail {
            sharpen_amount: 80.0,
            sharpen_radius: 2.5,
            ..Default::default()
        }),
        ..Default::default()
    };
    let recipe_global_narrow = AdjustmentRecipe {
        detail: Some(Detail {
            sharpen_amount: 80.0,
            sharpen_radius: 0.6,
            ..Default::default()
        }),
        ..Default::default()
    };
    let recipe_local_replaced = AdjustmentRecipe {
        detail: Some(Detail {
            sharpen_amount: 80.0,
            sharpen_radius: 0.6,
            ..Default::default()
        }),
        masks: vec![full_coverage_mask(
            LocalAdjustments::default(),
            LocalDetail {
                sharpen_radius: Some(2.5),
                ..Default::default()
            },
            MaskLayer::default(),
        )],
        ..Default::default()
    };

    let exp_wide = apply_recipe(&img, &recipe_global_wide, None).unwrap();
    let exp_narrow = apply_recipe(&img, &recipe_global_narrow, None).unwrap();
    let exp_local = apply_recipe(&img, &recipe_local_replaced, None).unwrap();
    assert!(
        max_abs_diff(exp_wide.as_rgb8().unwrap(), exp_narrow.as_rgb8().unwrap()) > 5,
        "radius 2.5 must differ noticeably from radius 0.6 on the test image"
    );
    let exp_diff = max_abs_diff(exp_wide.as_rgb8().unwrap(), exp_local.as_rgb8().unwrap());
    assert!(
        exp_diff <= 1,
        "export: local sharpen_radius 2.5 must equal global radius 2.5 within 1 level (got {exp_diff})"
    );

    let prev_wide = session
        .render(&recipe_global_wide, None, PreviewStage::Drag)
        .unwrap();
    let prev_local = session
        .render(&recipe_local_replaced, None, PreviewStage::Drag)
        .unwrap();
    let prev_diff = max_abs_diff(&prev_wide.bytes, &prev_local.bytes);
    assert!(
        prev_diff <= 1,
        "preview: local sharpen_radius 2.5 must equal global radius 2.5 within 1 level (got {prev_diff})"
    );
}

#[test]
fn local_hot_pixel_removal_acts_only_where_the_mask_covers() {
    let (w, h) = (64u32, 64u32);
    let mut data = vec![20u8; (w * h * 3) as usize];
    let set_hot = |buf: &mut [u8], x: usize, y: usize| {
        let idx = (y * w as usize + x) * 3;
        buf[idx] = 255;
        buf[idx + 1] = 255;
        buf[idx + 2] = 255;
    };
    // One hot pixel inside the left-half mask, one outside in the right half.
    set_hot(&mut data, 16, 32);
    set_hot(&mut data, 48, 32);

    let img = ImageBuffer::Rgb8 {
        width: w,
        height: h,
        data,
    };
    let session = PreviewSession::new(&img).unwrap();

    let recipe_plain = AdjustmentRecipe::default();
    let recipe_masked = AdjustmentRecipe {
        masks: vec![left_half_mask(
            LocalAdjustments::default(),
            LocalDetail {
                hot_pixels: true,
                ..Default::default()
            },
        )],
        ..Default::default()
    };

    // Export
    let exp_plain = apply_recipe(&img, &recipe_plain, None).unwrap();
    let exp_masked = apply_recipe(&img, &recipe_masked, None).unwrap();
    let ep = exp_plain.as_rgb8().unwrap();
    let em = exp_masked.as_rgb8().unwrap();

    let covered_idx = (32 * w as usize + 16) * 3;
    let uncovered_idx = (32 * w as usize + 48) * 3;
    assert_eq!(&ep[covered_idx..covered_idx + 3], &[255, 255, 255]);
    assert!(
        em[covered_idx] <= 25 && em[covered_idx + 1] <= 25 && em[covered_idx + 2] <= 25,
        "export: covered hot pixel must be suppressed (got {:?})",
        &em[covered_idx..covered_idx + 3]
    );
    assert_eq!(
        &em[uncovered_idx..uncovered_idx + 3],
        &[255, 255, 255],
        "export: uncovered hot pixel must remain untouched"
    );
    for y in 0..h as usize {
        for x in 35..w as usize {
            let idx = (y * w as usize + x) * 3;
            assert_eq!(
                &ep[idx..idx + 3],
                &em[idx..idx + 3],
                "export: uncovered pixel ({x},{y}) must be byte-identical"
            );
        }
    }

    // Preview
    let prev_plain = session
        .render(&recipe_plain, None, PreviewStage::Drag)
        .unwrap();
    let prev_masked = session
        .render(&recipe_masked, None, PreviewStage::Drag)
        .unwrap();

    let prev_covered = (32 * w as usize + 16) * 4;
    let prev_uncovered = (32 * w as usize + 48) * 4;
    assert!(
        prev_masked.bytes[prev_covered] <= 25
            && prev_masked.bytes[prev_covered + 1] <= 25
            && prev_masked.bytes[prev_covered + 2] <= 25,
        "preview: covered hot pixel must be suppressed (got {:?})",
        &prev_masked.bytes[prev_covered..prev_covered + 3]
    );
    assert_eq!(
        &prev_masked.bytes[prev_uncovered..prev_uncovered + 3],
        &[255, 255, 255],
        "preview: uncovered hot pixel must remain untouched"
    );
    for y in 0..h as usize {
        for x in 35..w as usize {
            let idx = (y * w as usize + x) * 4;
            assert_eq!(
                &prev_plain.bytes[idx..idx + 4],
                &prev_masked.bytes[idx..idx + 4],
                "preview: uncovered pixel ({x},{y}) must be byte-identical"
            );
        }
    }
}
