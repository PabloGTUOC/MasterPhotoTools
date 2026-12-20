use phototools_core::config::{Config, Thresholds};
use phototools_core::jobs::NoEvents;
use phototools_core::ledger::Ledger;
use std::path::PathBuf;
use std::sync::Arc;

struct Fixture {
    _temp: tempfile::TempDir,
    config: Config,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library");
    std::fs::create_dir(&root).unwrap();

    let config = Config {
        roots: vec![root.canonicalize().unwrap()],
        thresholds: Thresholds::default(),
        database: temp.path().join("ledger.sqlite3"),
    };
    let root = root.canonicalize().unwrap();
    Fixture {
        _temp: temp,
        config,
        root,
    }
}

/// Helper to create a valid 2x2x2 cube LUT on disk.
fn create_test_cube(dir: &std::path::Path) -> PathBuf {
    let p = dir.join("test.cube");
    let content = "\
TITLE \"Test Cube\"
LUT_3D_SIZE 2
0.0 0.0 0.0
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 1.0 1.0
";
    std::fs::write(&p, content).unwrap();
    p
}

#[test]
fn apply_bulk_lut_refuses_when_the_lut_changed_after_the_reviewed_plan() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img_path = f.root.join("source.jpg");
    image::RgbImage::new(60, 40).save(&img_path).unwrap();

    let cube = create_test_cube(&f.root);
    rollchrome_desktop::commands::edit::import_lut_impl(&state, cube.to_string_lossy().to_string())
        .unwrap();

    let out_dir = f.root.join("graded_out");
    std::fs::create_dir_all(&out_dir).unwrap();

    // 1. User plans and reviews the dry run
    let plan = rollchrome_desktop::commands::edit::plan_bulk_lut_impl(
        &state,
        vec![img_path.to_string_lossy().to_string()],
        "test.cube".into(),
        1.0,
        out_dir.to_string_lossy().to_string(),
        false,
    )
    .unwrap();
    let reviewed_lut_sha256 = plan.lut_sha256;

    // 2. The LUT file on disk is modified after review
    let lut_in_lib = rollchrome_core::config::lut_dir(&f.config).join("test.cube");
    let modified_content = "\
TITLE \"Modified Test Cube\"
LUT_3D_SIZE 2
0.2 0.2 0.2
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 1.0 1.0
";
    std::fs::write(&lut_in_lib, modified_content).unwrap();

    // 3. User clicks Run with the reviewed hash
    let err = rollchrome_desktop::commands::edit::apply_bulk_lut_impl(
        &state,
        vec![img_path.to_string_lossy().to_string()],
        "test.cube".into(),
        1.0,
        out_dir.to_string_lossy().to_string(),
        reviewed_lut_sha256,
        false,
    )
    .unwrap_err();

    assert!(
        err.contains("changed on disk since the reviewed plan"),
        "must refuse execution when LUT changed after reviewed plan; got: {err}"
    );
}

#[test]
fn render_preview_returns_width_height_and_rgba_of_that_size() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img_path = f.root.join("photo.jpg");
    image::RgbImage::new(60, 40).save(&img_path).unwrap();

    let open_res = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap();

    assert_eq!(open_res.drag, (60, 40));
    assert_eq!(open_res.settle, (60, 40));
    assert_eq!(open_res.orientation, 1);
    assert!(!open_res.read_only);

    let bytes = rollchrome_desktop::commands::edit::render_preview_impl(
        &state,
        open_res.session_id,
        rollchrome_core::media::edit::AdjustmentRecipe::default(),
        Some(rollchrome_core::media::edit::preview::PreviewStage::Drag),
    )
    .unwrap();

    let width = u32::from_be_bytes(bytes[0..4].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[4..8].try_into().unwrap());
    let orientation = u32::from_be_bytes(bytes[8..12].try_into().unwrap());
    assert_eq!(width, 60);
    assert_eq!(height, 40);
    assert_eq!(orientation, 1);
    assert_eq!(
        bytes.len(),
        rollchrome_core::media::edit::PREVIEW_FRAME_HEADER_LEN + (60 * 40 * 4),
        "payload must contain the header and exactly width*height*4 RGBA bytes"
    );
    // A black frame: every pixel is counted, and every one is shadow-clipped.
    let pixels = u32::from_be_bytes(bytes[12..16].try_into().unwrap());
    let shadow_clipped = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    assert_eq!(pixels, 60 * 40);
    assert_eq!(shadow_clipped, 60 * 40);
}

#[test]
fn open_preview_reports_the_full_and_settle_dimensions() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img_path = f.root.join("hires.jpg");
    image::RgbImage::new(6000, 4000).save(&img_path).unwrap();

    let open_res = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap();

    assert_eq!(open_res.full_width, 6000);
    assert_eq!(open_res.full_height, 4000);
    assert_eq!(open_res.settle_width, 2560);
    assert_eq!(open_res.settle_height, 1706);
}

/// The overlay's coverage comes from the open session, frame-sized, and names a missing
/// mask rather than returning nothing (ED-20, G10).
#[test]
fn mask_coverage_is_served_for_the_open_preview() {
    use rollchrome_core::media::edit::{AdjustmentRecipe, LocalAdjustments, Mask, MaskKind};

    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img_path = f.root.join("photo.jpg");
    image::RgbImage::new(60, 40).save(&img_path).unwrap();
    let session = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap()
    .session_id;

    let recipe = AdjustmentRecipe {
        masks: vec![Mask {
            id: "top".into(),
            name: "Top".into(),
            kind: MaskKind::Linear {
                start: [0.5, 0.0],
                end: [0.5, 0.5],
            },
            invert: false,
            opacity: 1.0,
            enabled: true,
            // A new mask with nothing set yet is still shown.
            adjustments: LocalAdjustments::default(),
            strokes: Vec::new(),
            components: Vec::new(),
            detail: Default::default(),
            layer: Default::default(),
        }],
        ..Default::default()
    };

    let bytes = rollchrome_desktop::commands::edit::render_mask_coverage_impl(
        &state,
        session.clone(),
        recipe.clone(),
        "top".into(),
        None,
    )
    .unwrap();
    let w = u32::from_be_bytes(bytes[0..4].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[4..8].try_into().unwrap());
    assert_eq!((w, h), (60, 40));
    assert_eq!(bytes.len(), 8 + 60 * 40);
    let row = |y: usize| bytes[8 + y * 60 + 30];
    assert_eq!(row(0), 255, "full coverage at the start line");
    assert_eq!(row(39), 0, "none beyond the end line");

    let err = rollchrome_desktop::commands::edit::render_mask_coverage_impl(
        &state,
        session,
        recipe,
        "nope".into(),
        None,
    )
    .unwrap_err();
    assert!(err.contains("No mask nope"), "got: {err}");
}

/// Without the models on disk the panel is told so, and asking for a mask says what is
/// missing rather than failing obscurely (ED-23, G10).
#[test]
fn an_automatic_mask_without_its_model_is_refused_by_name() {
    use rollchrome_core::media::edit::AutoTarget;

    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let models = rollchrome_desktop::commands::auto_masks::auto_mask_models_impl(&state);
    assert_eq!(models.len(), 3);
    assert!(models.iter().all(|m| !m.present));
    assert!(models
        .iter()
        .any(|m| m.target == AutoTarget::Subject && m.bytes == 972_666_916));

    let img_path = f.root.join("photo.jpg");
    image::RgbImage::new(64, 48).save(&img_path).unwrap();
    let session = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap()
    .session_id;

    let err = rollchrome_desktop::commands::auto_masks::make_auto_mask_impl(
        &state,
        &session,
        AutoTarget::Sky,
    )
    .unwrap_err();
    assert!(err.contains("not downloaded"), "got: {err}");

    let err = rollchrome_desktop::commands::auto_masks::make_auto_mask_impl(
        &state,
        "not-a-session",
        AutoTarget::Sky,
    )
    .unwrap_err();
    assert!(err.contains("closed or replaced"), "got: {err}");
}

#[test]
fn opening_a_second_preview_closes_the_first() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img1 = f.root.join("first.jpg");
    image::RgbImage::new(40, 40).save(&img1).unwrap();
    let img2 = f.root.join("second.jpg");
    image::RgbImage::new(80, 80).save(&img2).unwrap();

    let session1 = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img1.to_string_lossy().to_string(),
    )
    .unwrap()
    .session_id;

    let session2 = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img2.to_string_lossy().to_string(),
    )
    .unwrap()
    .session_id;

    assert_ne!(session1, session2);

    // Session 1 is now closed and must be refused
    let err = rollchrome_desktop::commands::edit::render_preview_impl(
        &state,
        session1,
        rollchrome_core::media::edit::AdjustmentRecipe::default(),
        None,
    )
    .unwrap_err();
    assert!(
        err.contains("closed or replaced"),
        "session 1 must be closed after opening session 2; got: {err}"
    );

    // Session 2 is active and succeeds
    let res = rollchrome_desktop::commands::edit::render_preview_impl(
        &state,
        session2,
        rollchrome_core::media::edit::AdjustmentRecipe::default(),
        None,
    );
    assert!(res.is_ok(), "session 2 must be active and renderable");
}

#[test]
fn a_saved_recipe_is_loaded_again_when_the_photo_is_reopened() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img = f.root.join("reopen.jpg");
    image::RgbImage::new(40, 40).save(&img).unwrap();

    let recipe = rollchrome_core::media::edit::AdjustmentRecipe {
        exposure: 1.5,
        temperature: -10.0,
        contrast: 25.0,
        ..Default::default()
    };

    let path_str = img.to_string_lossy().to_string();
    rollchrome_desktop::commands::edit::save_recipe_impl(&state, path_str.clone(), recipe).unwrap();

    // Reopen and load
    let loaded = rollchrome_desktop::commands::edit::load_recipe_impl(&state, path_str)
        .unwrap()
        .expect("saved recipe must be loaded");
    assert_eq!(loaded.exposure, 1.5);
    assert_eq!(loaded.temperature, -10.0);
    assert_eq!(loaded.contrast, 25.0);
}

#[test]
fn an_unreadable_sidecar_is_reported_not_treated_as_no_edits() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img = f.root.join("corrupt.jpg");
    image::RgbImage::new(40, 40).save(&img).unwrap();

    // Write invalid JSON to companion sidecar
    let sidecar = f.root.join("corrupt.jpg.photoedit");
    std::fs::write(&sidecar, b"not valid json").unwrap();

    let path_str = img.to_string_lossy().to_string();
    let err = rollchrome_desktop::commands::edit::load_recipe_impl(&state, path_str)
        .expect_err("unreadable sidecar must error, never return None");
    assert!(
        err.contains("JSON") || err.contains("syntax") || err.contains("corrupt"),
        "error must report the corrupted sidecar; got: {err}"
    );
}

#[test]
fn white_balance_at_refuses_an_unknown_session() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let err = rollchrome_desktop::commands::edit::white_balance_at_impl(
        &state,
        "nonexistent-session".into(),
        0.5,
        0.5,
    )
    .expect_err("unknown session must error");
    assert!(
        err.contains("No active preview session") || err.contains("closed or replaced"),
        "error must mention session failure; got: {err}"
    );
}

#[test]
fn colour_at_refuses_an_unknown_session() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let err = rollchrome_desktop::commands::edit::colour_at_impl(
        &state,
        "nonexistent-session".into(),
        0.5,
        0.5,
    )
    .expect_err("unknown session must error");
    assert!(
        err.contains("No active preview session") || err.contains("closed or replaced"),
        "error must mention session failure; got: {err}"
    );
}

#[test]
fn auto_tone_refuses_an_unknown_session() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let err =
        rollchrome_desktop::commands::edit::auto_tone_impl(&state, "nonexistent-session".into())
            .expect_err("unknown session must error");
    assert!(
        err.contains("No active preview session") || err.contains("closed or replaced"),
        "error must mention session failure; got: {err}"
    );
}

#[test]
fn an_object_mask_without_its_model_or_for_a_closed_session_is_refused() {
    use rollchrome_core::media::edit::ObjectClick;

    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let status = rollchrome_desktop::commands::auto_masks::object_model_status_impl(&state);
    assert!(!status.present);
    assert_eq!(status.bytes, 44_653_652);
    assert!(status.name.contains("MobileSAM"));

    let img_path = f.root.join("photo.jpg");
    image::RgbImage::new(64, 48).save(&img_path).unwrap();
    let session = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap()
    .session_id;

    // No selector yet, so the first click has the pixels to build one from.
    let (_, input, _) = state.object_selection_input(&session).unwrap();
    assert!(input.is_some());

    let clicks = [ObjectClick {
        u: 0.5,
        v: 0.5,
        add: true,
    }];
    let err =
        rollchrome_desktop::commands::auto_masks::select_object_impl(&state, &session, &clicks)
            .unwrap_err();
    assert!(err.contains("not downloaded"), "got: {err}");

    let err = rollchrome_desktop::commands::auto_masks::select_object_impl(
        &state,
        "not-a-session",
        &clicks,
    )
    .unwrap_err();
    assert!(err.contains("closed or replaced"), "got: {err}");
}

#[test]
fn ensure_look_lut_writes_into_lut_library() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let dto = rollchrome_desktop::commands::edit::ensure_look_lut_impl(
        &state,
        "builtin:fujifilm-classic-chrome".to_string(),
    )
    .expect("ensure look lut");

    assert_eq!(dto.name, "Builtin - Fujifilm Classic Chrome.cube");
    assert!(!dto.sha256.is_empty());

    let lut_dir = rollchrome_core::config::lut_dir(&f.config);
    let target = lut_dir.join(&dto.name);
    assert!(target.exists());
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("LUT_3D_SIZE 65"));

    // Second call returns same dto without rewriting
    let dto2 = rollchrome_desktop::commands::edit::ensure_look_lut_impl(
        &state,
        "builtin:fujifilm-classic-chrome".to_string(),
    )
    .expect("second ensure look lut");
    assert_eq!(dto.name, dto2.name);
    assert_eq!(dto.sha256, dto2.sha256);
}

#[test]
fn open_preview_carries_no_warnings_for_a_jpeg() {
    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img_path = f.root.join("fixture.jpg");
    image::RgbImage::new(60, 40).save(&img_path).unwrap();

    let open_res = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap();

    assert!(open_res.warnings.is_empty());
}

#[test]
fn a_mask_lut_is_resolved_for_the_preview_and_a_missing_one_names_the_mask() {
    use rollchrome_core::media::edit::{
        AdjustmentRecipe, LocalAdjustments, LocalDetail, LutRef, Mask, MaskKind, MaskLayer,
        PreviewStage, PREVIEW_FRAME_HEADER_LEN,
    };

    let f = fixture();
    let ledger = Ledger::open(&f.config.database).unwrap();
    let state = rollchrome_desktop::AppState::new(f.config.clone(), ledger, Arc::new(NoEvents));

    let img_path = f.root.join("masked_lut.jpg");
    image::RgbImage::from_pixel(48, 32, image::Rgb([128, 128, 128]))
        .save(&img_path)
        .unwrap();

    // Non-identity LUT that shifts mid-grey clearly warm so we can confirm it rendered.
    let cube_path = f.root.join("warm_sky.cube");
    let cube_content = "\
TITLE \"Warm Sky\"
LUT_3D_SIZE 2
0.0 0.0 0.0
1.0 0.0 0.0
0.0 0.8 0.0
1.0 0.8 0.0
0.2 0.0 0.5
1.0 0.2 0.5
0.2 0.8 0.5
1.0 0.9 0.6
";
    std::fs::write(&cube_path, cube_content).unwrap();
    let imported = rollchrome_desktop::commands::edit::import_lut_impl(
        &state,
        cube_path.to_string_lossy().to_string(),
    )
    .unwrap();

    let session_id = rollchrome_desktop::commands::edit::open_preview_impl(
        &state,
        img_path.to_string_lossy().to_string(),
    )
    .unwrap()
    .session_id;

    let baseline = rollchrome_desktop::commands::edit::render_preview_impl(
        &state,
        session_id.clone(),
        AdjustmentRecipe::default(),
        Some(PreviewStage::Drag),
    )
    .unwrap();

    let recipe_with_lut = AdjustmentRecipe {
        masks: vec![Mask {
            id: "sky".into(),
            name: "Sky LUT".into(),
            kind: MaskKind::Linear {
                start: [0.0, 2.0],
                end: [0.0, 3.0],
            },
            invert: false,
            opacity: 1.0,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                lut: Some(LutRef {
                    name: imported.name.clone(),
                    sha256: imported.sha256.clone(),
                }),
                lut_intensity: 1.0,
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        }],
        ..Default::default()
    };

    let rendered = rollchrome_desktop::commands::edit::render_preview_impl(
        &state,
        session_id.clone(),
        recipe_with_lut,
        Some(PreviewStage::Drag),
    )
    .unwrap();
    assert_ne!(
        &baseline[PREVIEW_FRAME_HEADER_LEN..],
        &rendered[PREVIEW_FRAME_HEADER_LEN..],
        "resolved mask LUT must change the preview pixels"
    );

    let recipe_missing = AdjustmentRecipe {
        masks: vec![Mask {
            id: "missing_mask".into(),
            name: "Warm Shadows".into(),
            kind: MaskKind::Linear {
                start: [0.0, 2.0],
                end: [0.0, 3.0],
            },
            invert: false,
            opacity: 1.0,
            enabled: true,
            adjustments: LocalAdjustments::default(),
            detail: LocalDetail::default(),
            layer: MaskLayer {
                lut: Some(LutRef {
                    name: "DeletedStock.cube".into(),
                    sha256: "e".repeat(64),
                }),
                lut_intensity: 0.8,
                ..Default::default()
            },
            strokes: Vec::new(),
            components: Vec::new(),
        }],
        ..Default::default()
    };

    let err = rollchrome_desktop::commands::edit::render_preview_impl(
        &state,
        session_id,
        recipe_missing.clone(),
        Some(PreviewStage::Drag),
    )
    .unwrap_err();
    assert!(
        err.contains("DeletedStock.cube") && err.contains("Warm Shadows"),
        "missing mask LUT error must name LUT and mask; got: {err}"
    );

    // Export command also refuses with the mask and LUT names.
    let out_dir = f.root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let export_err = rollchrome_desktop::commands::edit::export_edited_image_impl(
        &state,
        img_path.to_string_lossy().to_string(),
        recipe_missing,
        out_dir.to_string_lossy().to_string(),
    )
    .unwrap_err();
    assert!(
        export_err.contains("DeletedStock.cube") && export_err.contains("Warm Shadows"),
        "export missing mask LUT error must name LUT and mask; got: {export_err}"
    );
}
