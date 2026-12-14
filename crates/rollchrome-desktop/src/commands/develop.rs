//! Develop desktop commands (DV-2b, RP-1).
//!
//! Transport only (G1); follows `commands/bulk_edit.rs`.

use super::{describe, resolve_input, resolve_output, CommandResult};
use crate::AppState;
use phototools_core::config::Config;
use rollchrome_core::media::develop::OutputFormat;
use rollchrome_core::media::film::Grain;
use rollchrome_core::media::looks::builtin::BuiltinLookInfo;
use rollchrome_core::tools::develop::{
    plan_develop_with as core_plan_develop_with, DevelopItem, DevelopOutput, DevelopPlan,
};
use rollchrome_core::tools::develop_folder::FolderStore;
use tauri::{Manager, State};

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

/// Lists all shipped built-in film looks.
#[tauri::command]
pub fn list_builtin_looks() -> CommandResult<Vec<BuiltinLookInfo>> {
    Ok(list_builtin_looks_impl())
}

pub fn list_builtin_looks_impl() -> Vec<BuiltinLookInfo> {
    rollchrome_core::media::looks::builtin::builtin_look_list()
}

/// Lists all simulated film stocks (DV-4).
#[tauri::command]
pub fn list_film_looks() -> CommandResult<Vec<BuiltinLookInfo>> {
    Ok(list_film_looks_impl())
}

pub fn list_film_looks_impl() -> Vec<BuiltinLookInfo> {
    rollchrome_core::media::film::film_look_list()
}

/// Saves a film stock as a `.cube` LUT into `<folder>/Developed` and returns its path (DV-6).
///
/// The making takes a second or two on the CPU, so it runs off the command thread.
#[tauri::command]
pub async fn save_film_lut(
    folder: String,
    stock: String,
    balance: rollchrome_core::media::film::LutBalance,
    app: tauri::AppHandle,
) -> CommandResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        save_film_lut_impl(&state, folder, stock, balance)
    })
    .await
    .map_err(|e| format!("saving the LUT stopped unexpectedly: {e}"))?
}

pub fn save_film_lut_impl(
    state: &AppState,
    folder: String,
    stock: String,
    balance: rollchrome_core::media::film::LutBalance,
) -> CommandResult<String> {
    let config = state.config();
    let resolved_folder = resolve_input(&config, &folder)?;
    // G5: the LUT goes beside the photographs, so a folder on a card is refused like Develop's.
    rollchrome_core::tools::develop_folder::refuse_card_folder(
        &resolved_folder,
        rollchrome_core::tools::edit::find_volume_root,
    )
    .map_err(describe)?;
    let dev_folder = resolve_output(
        &config,
        &resolved_folder.join("Developed").to_string_lossy(),
    )?;
    let film_data_dir = rollchrome_core::config::film_data_dir(&config);
    let lut = rollchrome_core::media::film::film_lut(&stock, balance, &film_data_dir)
        .map_err(describe)?;
    std::fs::create_dir_all(&dev_folder).map_err(|e| e.to_string())?;
    // An existing LUT of the same name is replaced: the content is deterministic, so the old file
    // can only be the same picture or one from an older engine.
    let path = dev_folder.join(&lut.file_name);
    std::fs::write(&path, lut.cube).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

/// Lists non-recursive RAW files in a folder, sorted by name.
#[tauri::command]
pub fn list_develop_folder(
    folder: String,
    state: State<'_, AppState>,
) -> CommandResult<Vec<String>> {
    list_develop_folder_impl(&state, folder)
}

pub fn list_develop_folder_impl(state: &AppState, folder: String) -> CommandResult<Vec<String>> {
    let config = state.config();
    let resolved_folder = resolve_input(&config, &folder)?;
    rollchrome_core::tools::develop_folder::raw_names(&resolved_folder).map_err(describe)
}

/// Generates an upright thumbnail JPEG (long edge 360) for a RAW file.
#[tauri::command]
pub async fn develop_thumbnail(
    folder: String,
    name: String,
    app: tauri::AppHandle,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        develop_thumbnail_impl(&state, folder, name)
    })
    .await
    .map_err(|e| format!("thumbnail generation panicked: {e}"))?
    .map(tauri::ipc::Response::new)
}

pub fn develop_thumbnail_impl(
    state: &AppState,
    folder: String,
    name: String,
) -> Result<Vec<u8>, String> {
    validate_filename(&name).map_err(describe)?;
    let config = state.config();
    let resolved_folder = resolve_input(&config, &folder)?;
    let path = resolved_folder.join(name);
    rollchrome_core::tools::develop_folder::thumbnail(&path, 360).map_err(describe)
}

/// Generates or renders an upright develop preview JPEG for display (DV-4: takes grain, DV-5: takes
/// noise_reduction, DV-9: takes lens_correction).
// A Tauri command receives its arguments by name from the front end; grouping them would change the IPC contract.
#[allow(clippy::too_many_arguments)]
/// Default slider values for a RAW photograph: Apple's neutral defaults (when available) and
/// as-shot white balance for both Apple and Rollchrome (AR-2, QL-2).
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct NeutralDefaults {
    pub noise_reduction: Option<f32>,
    pub sharpness: Option<f32>,
    pub temperature: Option<f32>,
    pub tint: Option<f32>,
    pub apple_temperature: Option<f32>,
    pub apple_tint: Option<f32>,
}

#[tauri::command]
pub async fn develop_shot_info(
    folder: String,
    name: String,
    app: tauri::AppHandle,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        develop_shot_info_impl(&state, folder, name)
    })
    .await
    .map_err(|e| format!("develop shot info panicked: {e}"))?
}

pub fn develop_shot_info_impl(
    state: &AppState,
    folder: String,
    name: String,
) -> Result<Option<String>, String> {
    validate_filename(&name).map_err(describe)?;
    let config = state.config();
    let resolved_folder = resolve_input(&config, &folder)?;
    let path = resolved_folder.join(name);
    let raw = state.get_or_read_raw_bytes(&path).map_err(describe)?;
    Ok(rollchrome_core::media::develop::shot_info(&raw).and_then(|s| s.caption()))
}

#[tauri::command]
pub async fn develop_neutral_defaults(
    folder: String,
    name: String,
    app: tauri::AppHandle,
) -> Result<Option<NeutralDefaults>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        develop_neutral_defaults_impl(&state, folder, name)
    })
    .await
    .map_err(|e| format!("develop neutral defaults panicked: {e}"))?
}

pub fn develop_neutral_defaults_impl(
    state: &AppState,
    folder: String,
    name: String,
) -> Result<Option<NeutralDefaults>, String> {
    validate_filename(&name).map_err(describe)?;
    let config = state.config();
    let resolved_folder = resolve_input(&config, &folder)?;
    let path = resolved_folder.join(name);
    let raw = state.get_or_read_raw_bytes(&path).map_err(describe)?;
    let apple = rollchrome_core::tools::develop::apple_neutral_defaults(&raw);
    let as_shot = rollchrome_core::media::develop::corrections::as_shot_white(&raw);
    if apple.is_none() && as_shot.is_none() {
        return Ok(None);
    }
    Ok(Some(NeutralDefaults {
        noise_reduction: apple.map(|a| a.noise_reduction),
        sharpness: apple.map(|a| a.sharpness),
        temperature: as_shot
            .map(|(k, _)| k)
            .or_else(|| apple.map(|a| a.temperature)),
        tint: as_shot.map(|_| 0.0).or_else(|| apple.map(|_| 0.0)),
        apple_temperature: apple.map(|a| a.temperature),
        apple_tint: apple.map(|a| a.tint),
    }))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn preview_develop(
    folder: String,
    name: String,
    look: Option<String>,
    exposure_ev: f32,
    draft: bool,
    grain: Option<Grain>,
    noise_reduction: Option<f32>,
    lens_correction: Option<bool>,
    apple_noise_reduction: Option<f32>,
    apple_sharpness: Option<f32>,
    temperature: Option<f32>,
    tint: Option<f32>,
    contrast: Option<f32>,
    highlights: Option<f32>,
    shadows: Option<f32>,
    daylight_filter: Option<bool>,
    app: tauri::AppHandle,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        preview_develop_impl(
            &state,
            folder,
            name,
            look,
            exposure_ev,
            draft,
            grain,
            noise_reduction,
            lens_correction.unwrap_or(false),
            apple_noise_reduction,
            apple_sharpness,
            temperature,
            tint,
            contrast,
            highlights,
            shadows,
            daylight_filter.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| format!("preview develop panicked: {e}"))?
    .map(tauri::ipc::Response::new)
}

// A Tauri command receives its arguments by name from the front end; grouping them would change the IPC contract.
#[allow(clippy::too_many_arguments)]
pub fn preview_develop_impl(
    state: &AppState,
    folder: String,
    name: String,
    look: Option<String>,
    exposure_ev: f32,
    draft: bool,
    grain: Option<Grain>,
    noise_reduction: Option<f32>,
    lens_correction: bool,
    apple_noise_reduction: Option<f32>,
    apple_sharpness: Option<f32>,
    temperature: Option<f32>,
    tint: Option<f32>,
    contrast: Option<f32>,
    highlights: Option<f32>,
    shadows: Option<f32>,
    daylight_filter: bool,
) -> Result<Vec<u8>, String> {
    validate_filename(&name).map_err(describe)?;
    let config = state.config();
    let resolved_folder = resolve_input(&config, &folder)?;
    let path = resolved_folder.join(name);
    let film_data_dir = rollchrome_core::config::film_data_dir(&config);

    let corrections = rollchrome_core::media::develop::corrections::Corrections {
        temperature,
        tint: tint.unwrap_or(0.0),
        contrast: contrast.unwrap_or(0.0),
        highlights: highlights.unwrap_or(0.0),
        shadows: shadows.unwrap_or(0.0),
    };
    corrections.validate().map_err(describe)?;

    let look_obj = if let Some(look_id) = look {
        let lut_dir = rollchrome_core::config::lut_dir(&config);
        let store =
            FolderStore::with_film_data(resolved_folder, lut_dir, Some(film_data_dir.clone()));
        let l =
            rollchrome_core::tools::develop::resolve_look(&look_id, &store).map_err(describe)?;
        Some(l)
    } else {
        None
    };

    if matches!(
        look_obj,
        Some(rollchrome_core::tools::develop::ResolvedLook::Neutral {
            engine: rollchrome_core::tools::develop::NeutralEngine::Apple
        })
    ) {
        let raw = state.get_or_read_raw_bytes(&path).map_err(describe)?;
        if let Some(Ok(rendered)) = rollchrome_core::tools::develop::render_apple_neutral_preview(
            &raw,
            exposure_ev,
            lens_correction,
            apple_noise_reduction,
            apple_sharpness,
            &corrections,
            draft,
        ) {
            return rollchrome_core::media::develop::encode_develop_frame(&rendered.bytes)
                .map_err(describe);
        }
    }

    let preview = state
        .get_or_create_develop_preview_with(&path, lens_correction)
        .map_err(describe)?;
    let grain_setting = grain.unwrap_or(Grain::Fine);
    let nr = noise_reduction.unwrap_or(0.0);
    let rendered = preview
        .render_with_corrections(
            look_obj.as_ref().map(Into::into),
            exposure_ev,
            grain_setting,
            nr,
            &corrections,
            daylight_filter,
            draft,
            Some(&film_data_dir),
        )
        .map_err(describe)?;
    rollchrome_core::media::develop::encode_develop_frame(&rendered.bytes).map_err(describe)
}

#[tauri::command]
pub fn plan_develop(
    folder: String,
    items: Vec<DevelopItem>,
    format: OutputFormat,
    output: Option<DevelopOutput>,
    state: State<'_, AppState>,
) -> CommandResult<DevelopPlan> {
    plan_develop_impl(&state, folder, items, format, output.unwrap_or_default())
}

/// The input folder and the output folder of a develop run, both resolved against the roots (G6)
/// and refused on a card (G5). The output is `None` for `Developed` beside the photographs.
fn develop_folders(
    config: &Config,
    folder: &str,
    output: &DevelopOutput,
    format: OutputFormat,
) -> CommandResult<(std::path::PathBuf, Option<std::path::PathBuf>)> {
    output.check(format).map_err(describe)?;
    let resolved_folder = resolve_input(config, folder)?;
    rollchrome_core::tools::develop_folder::refuse_card_folder(
        &resolved_folder,
        rollchrome_core::tools::edit::find_volume_root,
    )
    .map_err(describe)?;
    let custom = match &output.folder {
        None => {
            let dev_folder = resolved_folder.join("Developed");
            resolve_output(config, &dev_folder.to_string_lossy())?;
            None
        }
        Some(dir) => {
            let dir = resolve_output(config, dir)?;
            rollchrome_core::tools::develop_folder::refuse_card_folder(
                &dir,
                rollchrome_core::tools::edit::find_volume_root,
            )
            .map_err(describe)?;
            Some(dir)
        }
    };
    Ok((resolved_folder, custom))
}

/// The plan's view of the output: the chosen folder recorded as the resolved path.
fn planned_output(output: &DevelopOutput, custom: &Option<std::path::PathBuf>) -> DevelopOutput {
    DevelopOutput {
        folder: custom.as_ref().map(|d| d.display().to_string()),
        ..output.clone()
    }
}

pub fn plan_develop_impl(
    state: &AppState,
    folder: String,
    items: Vec<DevelopItem>,
    format: OutputFormat,
    output: DevelopOutput,
) -> CommandResult<DevelopPlan> {
    let config = state.config();
    let (resolved_folder, custom) = develop_folders(&config, &folder, &output, format)?;

    let lut_dir = rollchrome_core::config::lut_dir(&config);
    let film_data_dir = rollchrome_core::config::film_data_dir(&config);
    let mut store = FolderStore::with_film_data(resolved_folder, lut_dir, Some(film_data_dir));
    if let Some(dir) = &custom {
        store = store.with_output_dir(dir.clone());
    }
    let existing = store.existing_outputs().map_err(describe)?;
    Ok(core_plan_develop_with(
        &items,
        format,
        &planned_output(&output, &custom),
        &existing,
    ))
}

#[tauri::command]
pub fn apply_develop(
    folder: String,
    items: Vec<DevelopItem>,
    format: OutputFormat,
    output: Option<DevelopOutput>,
    state: State<'_, AppState>,
) -> CommandResult<String> {
    apply_develop_impl(&state, folder, items, format, output.unwrap_or_default())
}

pub fn apply_develop_impl(
    state: &AppState,
    folder: String,
    items: Vec<DevelopItem>,
    format: OutputFormat,
    output: DevelopOutput,
) -> CommandResult<String> {
    let config = state.config();
    let (resolved_folder, custom) = develop_folders(&config, &folder, &output, format)?;
    let output = planned_output(&output, &custom);

    let lut_dir = rollchrome_core::config::lut_dir(&config);
    let film_data_dir = rollchrome_core::config::film_data_dir(&config);
    let total = items.len() as u64;

    state
        .jobs
        .spawn("develop", total, move |progress| {
            let mut store =
                FolderStore::with_film_data(resolved_folder, lut_dir, Some(film_data_dir));
            if let Some(dir) = custom {
                store = store.with_output_dir(dir);
            }
            let existing = store.existing_outputs()?;
            let plan = core_plan_develop_with(&items, format, &output, &existing);
            let skipped = plan.skipped.clone();
            let summary = rollchrome_core::tools::develop::execute_develop_with(
                plan,
                &mut store,
                progress,
                rollchrome_core::tools::develop::Concurrency::for_this_machine(
                    rollchrome_core::tools::develop::DEFAULT_JOBS,
                ),
            );
            let all_skipped = [skipped, summary.metadata_skipped].concat();
            Ok(phototools_core::tools::summarise(
                summary.developed.len(),
                "developed",
                summary.failures.len(),
                &all_skipped,
                phototools_core::media::raw::RAW_EXTENSIONS,
            ))
        })
        .map_err(describe)
}
