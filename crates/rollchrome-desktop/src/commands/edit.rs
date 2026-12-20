//! Editing and LUT management desktop commands (ED-6).
//!
//! Transport layer only (G1): path resolution against configured roots (G6),
//! input/output validation including Publishing folder refusal (MV-16.7),
//! and delegation to `phototools-core`.

use super::{describe, resolve_input, resolve_inputs, resolve_output, CommandResult};
use crate::AppState;
use phototools_core::tools::{Skip, Tool};
use rollchrome_core::media::edit::pipeline::AdjustmentRecipe;
use rollchrome_core::media::edit::preview::{
    encode_preview_frame, AutoTone, PreviewStage, WhiteBalancePick,
};
use rollchrome_core::tools::edit::ExportResult;
use rollchrome_core::tools::lut::{BulkLutParams, BulkLutTool};
use rollchrome_core::tools::lut_library::{
    find_lut_by_name_or_sha256, import_lut as core_import_lut, list_luts as core_list_luts,
    resolve_mask_luts, resolve_recipe_lut, LutEntry, LutLibraryList,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{Manager, State};

/// Result summary of a bulk LUT dry run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkLutPlanSummary {
    pub actions_count: usize,
    pub skipped: Vec<Skip>,
    pub lut_sha256: String,
    pub sample_frames: Vec<String>,
}

/// Metadata, proxy dimensions, orientation, and card safety status returned when opening a preview session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenPreviewResult {
    pub session_id: String,
    pub drag: (u32, u32),
    pub settle: (u32, u32),
    pub full_width: u32,
    pub full_height: u32,
    pub settle_width: u32,
    pub settle_height: u32,
    pub orientation: u32,
    pub read_only: bool,
    pub source_sha256: String,
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------------------
// 1. Recipes
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn load_recipe(
    path: String,
    state: State<'_, AppState>,
) -> CommandResult<Option<AdjustmentRecipe>> {
    load_recipe_impl(&state, path)
}

pub fn load_recipe_impl(state: &AppState, path: String) -> CommandResult<Option<AdjustmentRecipe>> {
    let config = state.config();
    let resolved = resolve_input(&config, &path)?;
    rollchrome_core::tools::edit::load_recipe_for_image(&resolved).map_err(describe)
}

#[tauri::command]
pub fn save_recipe(
    path: String,
    recipe: AdjustmentRecipe,
    state: State<'_, AppState>,
) -> CommandResult<String> {
    save_recipe_impl(&state, path, recipe)
}

pub fn save_recipe_impl(
    state: &AppState,
    path: String,
    recipe: AdjustmentRecipe,
) -> CommandResult<String> {
    let config = state.config();
    let resolved = resolve_input(&config, &path)?;
    let saved = rollchrome_core::tools::edit::save_recipe(&resolved, &recipe).map_err(describe)?;
    Ok(saved.display().to_string())
}

// ---------------------------------------------------------------------------
// 2. Export
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn export_edited_image(
    path: String,
    recipe: AdjustmentRecipe,
    out_dir: String,
    options: Option<rollchrome_core::tools::ExportOptions>,
    state: State<'_, AppState>,
) -> CommandResult<ExportResult> {
    export_edited_image_with_options_impl(&state, path, recipe, out_dir, options)
}

pub fn export_edited_image_impl(
    state: &AppState,
    path: String,
    recipe: AdjustmentRecipe,
    out_dir: String,
) -> CommandResult<ExportResult> {
    export_edited_image_with_options_impl(state, path, recipe, out_dir, None)
}

pub fn export_edited_image_with_options_impl(
    state: &AppState,
    path: String,
    recipe: AdjustmentRecipe,
    out_dir: String,
    options: Option<rollchrome_core::tools::ExportOptions>,
) -> CommandResult<ExportResult> {
    let config = state.config();
    let resolved_path = resolve_input(&config, &path)?;
    // Enforces G6 roots AND Publishing refusal (MV-16.7)
    let resolved_out = resolve_output(&config, &out_dir)?;

    let lut_dir = rollchrome_core::config::lut_dir(&config);
    let lut_opt = match &recipe.lut {
        Some(lut_ref) => {
            let (_, lut) = resolve_recipe_lut(&lut_dir, lut_ref).map_err(describe)?;
            Some(lut)
        }
        None => None,
    };
    let mask_luts = resolve_mask_luts(&lut_dir, &recipe).map_err(describe)?;

    let opts = options.unwrap_or_default();
    rollchrome_core::tools::edit::export_edited_image_with_options(
        &resolved_path,
        &recipe,
        lut_opt.as_ref(),
        &mask_luts,
        &resolved_out,
        &opts,
    )
    .map_err(describe)
}

// ---------------------------------------------------------------------------
// 3. Bulk LUT
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn plan_bulk_lut(
    inputs: Vec<String>,
    lut: String,
    intensity: f32,
    out_dir: String,
    recursive: Option<bool>,
    state: State<'_, AppState>,
) -> CommandResult<BulkLutPlanSummary> {
    plan_bulk_lut_impl(
        &state,
        inputs,
        lut,
        intensity,
        out_dir,
        recursive.unwrap_or(false),
    )
}

pub fn plan_bulk_lut_impl(
    state: &AppState,
    inputs: Vec<String>,
    lut: String,
    intensity: f32,
    out_dir: String,
    recursive: bool,
) -> CommandResult<BulkLutPlanSummary> {
    let config = state.config();
    let resolved_inputs = resolve_inputs(&config, &inputs)?;
    // Enforces G6 roots AND Publishing refusal (MV-16.7)
    let resolved_out = resolve_output(&config, &out_dir)?;

    let lut_dir = rollchrome_core::config::lut_dir(&config);
    let (lut_path, lut_obj) = find_lut_by_name_or_sha256(&lut_dir, &lut)
        .map_err(describe)?
        .ok_or_else(|| format!("LUT '{lut}' was not found in the library"))?;

    let mut params = BulkLutParams::new(resolved_inputs, lut_path, intensity, resolved_out);
    params.recursive = recursive;
    let plan = BulkLutTool.plan(&params).map_err(describe)?.data;
    let sample_frames = rollchrome_core::tools::lut::sample_frames(&plan, 3)
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    let lut_sha256 = plan
        .actions
        .first()
        .map(|a| a.lut_sha256.clone())
        .unwrap_or(lut_obj.sha256);

    Ok(BulkLutPlanSummary {
        actions_count: plan.actions.len(),
        skipped: plan.skipped,
        lut_sha256,
        sample_frames,
    })
}

#[tauri::command]
pub fn apply_bulk_lut(
    inputs: Vec<String>,
    lut: String,
    intensity: f32,
    out_dir: String,
    reviewed_lut_sha256: String,
    recursive: Option<bool>,
    state: State<'_, AppState>,
) -> CommandResult<String> {
    apply_bulk_lut_impl(
        &state,
        inputs,
        lut,
        intensity,
        out_dir,
        reviewed_lut_sha256,
        recursive.unwrap_or(false),
    )
}

pub fn apply_bulk_lut_impl(
    state: &AppState,
    inputs: Vec<String>,
    lut: String,
    intensity: f32,
    out_dir: String,
    reviewed_lut_sha256: String,
    recursive: bool,
) -> CommandResult<String> {
    let config = state.config();
    let resolved_inputs = resolve_inputs(&config, &inputs)?;
    let resolved_out = resolve_output(&config, &out_dir)?;

    let lut_dir = rollchrome_core::config::lut_dir(&config);
    let (lut_path, _) = find_lut_by_name_or_sha256(&lut_dir, &lut)
        .map_err(describe)?
        .ok_or_else(|| format!("LUT '{lut}' was not found in the library"))?;

    // The reviewed-hash invariant check:
    // If the file at lut_path changed on disk since the plan the user reviewed,
    // refuse before running or spawning.
    let current_lut =
        rollchrome_core::media::edit::lut::Lut::from_file(&lut_path).map_err(describe)?;
    if current_lut.sha256 != reviewed_lut_sha256 {
        return Err(format!(
            "The LUT file changed on disk since the reviewed plan (expected {}, found {}); please run another dry run",
            reviewed_lut_sha256, current_lut.sha256
        ));
    }

    let total = resolved_inputs.len() as u64;
    let mut params = BulkLutParams::new(resolved_inputs, lut_path, intensity, resolved_out);
    params.recursive = recursive;
    let expected_hash = reviewed_lut_sha256;

    state
        .jobs
        .spawn("bulk_lut", total, move |progress| {
            let plan = BulkLutTool.plan(&params)?.data;
            if let Some(first) = plan.actions.first() {
                if first.lut_sha256 != expected_hash {
                    return Err(phototools_core::error::Error::Refused(format!(
                        "The LUT file changed on disk since the reviewed plan (expected {}, found {}); please run another dry run",
                        expected_hash, first.lut_sha256
                    )));
                }
            }
            let skipped = plan.skipped.clone();
            let summary = BulkLutTool.apply(plan, progress)?.data;
            let skipped = [skipped, summary.metadata_skipped.clone()].concat();
            Ok(phototools_core::tools::summarise(
                summary.written.len(),
                "graded",
                summary.failures.len(),
                &skipped,
                &rollchrome_core::tools::lut::ACCEPTED,
            ))
        })
        .map_err(describe)
}

// ---------------------------------------------------------------------------
// 4. Preview
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn open_preview(path: String, state: State<'_, AppState>) -> CommandResult<OpenPreviewResult> {
    open_preview_impl(&state, path)
}

pub fn open_preview_impl(state: &AppState, path: String) -> CommandResult<OpenPreviewResult> {
    let config = state.config();
    let resolved = resolve_input(&config, &path)?;
    let info = state.open_preview(resolved).map_err(describe)?;
    Ok(OpenPreviewResult {
        session_id: info.session_id,
        drag: info.drag,
        settle: info.settle,
        full_width: info.full.0,
        full_height: info.full.1,
        settle_width: info.settle.0,
        settle_height: info.settle.1,
        orientation: info.orientation,
        read_only: info.read_only,
        source_sha256: info.source_sha256,
        warnings: info.warnings,
    })
}

#[tauri::command]
pub async fn render_preview(
    session_id: String,
    recipe: AdjustmentRecipe,
    stage: Option<PreviewStage>,
    app: tauri::AppHandle,
) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        render_preview_impl(&state, session_id, recipe, stage)
    })
    .await
    .map_err(|e| format!("render preview panicked: {e}"))?
    .map(Response::new)
}

pub fn render_preview_impl(
    state: &AppState,
    session_id: String,
    recipe: AdjustmentRecipe,
    stage: Option<PreviewStage>,
) -> Result<Vec<u8>, String> {
    let lut_dir = rollchrome_core::config::lut_dir(&state.config());
    let lut_opt = match &recipe.lut {
        Some(lut_ref) => {
            let (_, lut) = resolve_recipe_lut(&lut_dir, lut_ref).map_err(describe)?;
            Some(lut)
        }
        None => None,
    };
    let mask_luts = resolve_mask_luts(&lut_dir, &recipe).map_err(describe)?;
    let stage = stage.unwrap_or(PreviewStage::Drag);
    let frame = state
        .render_preview(&session_id, &recipe, lut_opt.as_ref(), &mask_luts, stage)
        .map_err(describe)?;

    Ok(encode_preview_frame(&frame))
}

/// Where one mask acts on the current frame: width and height as big-endian `u32`, then
/// one coverage byte per pixel (ED-20). Binary, like `render_preview`, because a settle
/// frame's coverage is four million values.
#[tauri::command]
pub fn render_mask_coverage(
    session_id: String,
    recipe: AdjustmentRecipe,
    mask_id: String,
    stage: Option<PreviewStage>,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    let bytes = render_mask_coverage_impl(&state, session_id, recipe, mask_id, stage)?;
    Ok(Response::new(bytes))
}

pub fn render_mask_coverage_impl(
    state: &AppState,
    session_id: String,
    recipe: AdjustmentRecipe,
    mask_id: String,
    stage: Option<PreviewStage>,
) -> Result<Vec<u8>, String> {
    let (w, h, coverage) = state
        .mask_coverage(
            &session_id,
            &recipe,
            &mask_id,
            stage.unwrap_or(PreviewStage::Drag),
        )
        .map_err(describe)?;
    let mut payload = Vec::with_capacity(8 + coverage.len());
    payload.extend_from_slice(&w.to_be_bytes());
    payload.extend_from_slice(&h.to_be_bytes());
    payload.extend_from_slice(&coverage);
    Ok(payload)
}

#[tauri::command]
pub fn close_preview(session_id: String, state: State<'_, AppState>) -> CommandResult<()> {
    close_preview_impl(&state, session_id)
}

pub fn close_preview_impl(state: &AppState, session_id: String) -> CommandResult<()> {
    state.close_preview(&session_id);
    Ok(())
}

#[tauri::command]
pub fn white_balance_at(
    session_id: String,
    x: f32,
    y: f32,
    state: State<'_, AppState>,
) -> CommandResult<WhiteBalancePick> {
    white_balance_at_impl(&state, session_id, x, y)
}

pub fn white_balance_at_impl(
    state: &AppState,
    session_id: String,
    x: f32,
    y: f32,
) -> CommandResult<WhiteBalancePick> {
    state.white_balance_at(&session_id, x, y).map_err(describe)
}

#[tauri::command]
pub async fn colour_at(
    session_id: String,
    x: f32,
    y: f32,
    state: State<'_, AppState>,
) -> CommandResult<rollchrome_core::media::edit::point_colour::PickedColour> {
    colour_at_impl(&state, session_id, x, y)
}

pub fn colour_at_impl(
    state: &AppState,
    session_id: String,
    x: f32,
    y: f32,
) -> CommandResult<rollchrome_core::media::edit::point_colour::PickedColour> {
    state.colour_at(&session_id, x, y).map_err(describe)
}

#[tauri::command]
pub fn auto_tone(session_id: String, state: State<'_, AppState>) -> CommandResult<AutoTone> {
    auto_tone_impl(&state, session_id)
}

pub fn auto_tone_impl(state: &AppState, session_id: String) -> CommandResult<AutoTone> {
    state.auto_tone(&session_id).map_err(describe)
}

// ---------------------------------------------------------------------------
// 5. Managed LUT Library
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_luts(state: State<'_, AppState>) -> CommandResult<LutLibraryList> {
    list_luts_impl(&state)
}

pub fn list_luts_impl(state: &AppState) -> CommandResult<LutLibraryList> {
    let lut_dir = rollchrome_core::config::lut_dir(&state.config());
    core_list_luts(&lut_dir).map_err(describe)
}

#[tauri::command]
pub fn import_lut(path: String, state: State<'_, AppState>) -> CommandResult<LutEntry> {
    import_lut_impl(&state, path)
}

pub fn import_lut_impl(state: &AppState, path: String) -> CommandResult<LutEntry> {
    let config = state.config();
    let resolved = resolve_input(&config, &path)?;
    let lut_dir = rollchrome_core::config::lut_dir(&config);
    core_import_lut(&lut_dir, &resolved).map_err(describe)
}

/// Result of ensuring a look LUT in the managed library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LutRefDto {
    pub name: String,
    pub sha256: String,
}

/// Ensures a camera look or film simulation exists in the LUT library as an sRGB .cube (UI-3).
#[tauri::command]
pub async fn ensure_look_lut(look_id: String, app: tauri::AppHandle) -> CommandResult<LutRefDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        ensure_look_lut_impl(&state, look_id)
    })
    .await
    .map_err(|e| format!("ensuring look LUT panicked: {e}"))?
}

pub fn ensure_look_lut_impl(state: &AppState, look_id: String) -> CommandResult<LutRefDto> {
    let config = state.config();
    let library_dir = rollchrome_core::config::lut_dir(&config);
    let film_data_dir = rollchrome_core::config::film_data_dir(&config);
    let lut_ref =
        rollchrome_core::tools::look_luts::ensure_look_lut(&look_id, &library_dir, &film_data_dir)
            .map_err(describe)?;
    Ok(LutRefDto {
        name: lut_ref.name,
        sha256: lut_ref.sha256,
    })
}

fn validate_filename(name: &str) -> Result<(), phototools_core::error::Error> {
    if name.is_empty()
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(std::path::MAIN_SEPARATOR)
    {
        return Err(phototools_core::error::Error::Refused(format!(
            "filename '{name}' contains path separators or '..'"
        )));
    }
    Ok(())
}

/// An entry in an editable folder (UI-8).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditableEntryDto {
    pub name: String,
    pub edited: bool,
}

impl From<rollchrome_core::tools::EditableEntry> for EditableEntryDto {
    fn from(e: rollchrome_core::tools::EditableEntry) -> Self {
        Self {
            name: e.name,
            edited: e.edited,
        }
    }
}

/// Lists editable images in a folder (JPEGs, TIFFs, RAWs) with edit status (UI-8).
#[tauri::command]
pub fn list_edit_folder(
    folder: String,
    state: State<'_, AppState>,
) -> CommandResult<Vec<EditableEntryDto>> {
    list_edit_folder_impl(&state, folder)
}

pub fn list_edit_folder_impl(
    state: &AppState,
    folder: String,
) -> CommandResult<Vec<EditableEntryDto>> {
    let config = state.config();
    let resolved = resolve_input(&config, &folder)?;
    let entries = rollchrome_core::tools::editable_names(&resolved).map_err(describe)?;
    Ok(entries.into_iter().map(EditableEntryDto::from).collect())
}

/// Generates an upright thumbnail JPEG for an image in an edit folder (UI-8).
#[tauri::command]
pub async fn edit_thumbnail(
    folder: String,
    name: String,
    app: tauri::AppHandle,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        edit_thumbnail_impl(&state, folder, name)
    })
    .await
    .map_err(|e| format!("thumbnail generation panicked: {e}"))?
    .map(tauri::ipc::Response::new)
}

pub fn edit_thumbnail_impl(
    state: &AppState,
    folder: String,
    name: String,
) -> Result<Vec<u8>, String> {
    validate_filename(&name).map_err(describe)?;
    let config = state.config();
    let resolved = resolve_input(&config, &folder)?;
    let path = resolved.join(name);
    rollchrome_core::tools::edit_thumbnail(&path, 360).map_err(describe)
}
