# `ML-1` · The mask layer in the model

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/mask-layers-plan.md`](../rollchrome/mask-layers-plan.md), step `ML-1` · **Branch:** `ml-1`, cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

### Read first

- `CLAUDE.md` — **Ground rules** (G1–G11) and **Gates**. They apply to every line of this work.
- `docs/rollchrome/mask-layers-plan.md`, all of it. This is its first step.
- `crates/rollchrome-core/src/media/edit/masks.rs`, all of it: `LocalAdjustments`, `LocalDetail`,
  `Mask`, `Mask::is_identity`, `CompiledMasks`, `local_at`.
- `crates/rollchrome-core/src/media/edit/detail.rs`: `Detail`, `combine_detail`, `apply_detail`.
- `crates/rollchrome-core/src/media/edit/pipeline.rs`: `AdjustmentRecipe` and its `Default`,
  `LinearParams` (where `brightness` is evaluated, around `has_brightness`), `StageFlags`,
  `apply_adjustments_masked_with_base`, `apply_recipe_with_orientation`. **There are two
  pipelines**: this export one and the preview one in `preview.rs`; both read the same mask types.
- `crates/rollchrome-core/src/tools/edit.rs`: `CURRENT_RECIPE_VERSION`, `load_recipe`, `save_recipe`.
- `crates/rollchrome-core/src/tools/presets.rs` and `bulk_edit.rs`: where masks are cleared.
- `crates/rollchrome-core/tests/local_detail_tests.rs`: the pattern for the rendering tests here.
- `frontend/rollchrome/src/api.ts` (`Mask`, `LocalDetail`, `LocalAdjustments`),
  `frontend/rollchrome/src/views/Edit.vue` (`normaliseMask`, `cleanRecipeForSave`),
  `frontend/rollchrome/src/editHistory.ts`, `frontend/rollchrome/scripts/check-masks.mjs`.

### Goal

Today a mask can carry only fourteen values of its own: ten sliders (`LocalAdjustments`) and four
detail values (`LocalDetail`). The owner wants a mask to be a **selection the normal tools edit**:
select it, and Light, Colour and Detail act inside it — tone curve, HSL, point colour, black &
white, colour grading, LUT, looks, vignette, grain, noise reduction, sharpening, everything but the
crop. Later steps render those (ML-2) and build the screen (ML-3). **This step gives a mask
somewhere to store all of them**, raises the sidecar to version 4, and makes the three that fit the
paths that already exist actually render: **brightness** (a per-pixel formula, like exposure), and
**noise reduction and the sharpening settings** (through the local-detail frame RP-11b built).

Two promises the owner relies on: a photograph edited before this work **looks exactly the same
after it** (byte for byte), and an older build **refuses** a version-4 sidecar rather than opening
it and silently dropping what it does not understand.

### The design, which is not optional

1. **`LocalAdjustments` gains `brightness: f32`** (−100..100, same units as the global slider). It
   adds like the other ten: each pixel's brightness is the global value plus Σ (weight × the mask's).
   `add_scaled`, `is_zero`, `LinearParams::new` and whatever flag decides that the brightness stage
   runs must all include it, so a mask with brightness alone on a photograph with global brightness
   0 still runs the stage where it covers.
2. **`LocalDetail` gains**, all `#[serde(default)]` and each covered by `is_zero`:
   - `noise_luminance: f32`, `noise_colour: f32` — added to the global values, clamped to 0..100;
   - `sharpen_amount: f32` — added to the global `sharpen_amount`, in the **global** units (0..150),
     **alongside** the existing `sharpness` (which keeps its ×1.5 and is not removed: v3 sidecars
     carry it). Total: `global + sharpness × 1.5 + sharpen_amount`, clamped to 0..150;
   - `sharpen_radius: Option<f32>`, `sharpen_masking: Option<f32>` — a radius and a masking are not
     quantities that add, so when set they **replace** the global value inside the mask;
   - `hot_pixels: bool` — inside the mask, hot pixels are removed if either the global or the mask
     says so.

   `combine_detail` implements exactly this. Nothing else about local detail changes: the frame per
   mask, its cache and the blend are RP-11b's and stay as they are.
3. **`Mask` gains one field, `layer: MaskLayer`**, `#[serde(default, skip_serializing_if =
   "MaskLayer::is_identity")]`, defined in `masks.rs`:

   ```rust
   #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
   #[serde(default)]
   pub struct MaskLayer {
       #[serde(skip_serializing_if = "Option::is_none")] pub curves: Option<ToneCurves>,
       #[serde(skip_serializing_if = "Option::is_none")] pub hsl: Option<HslAdjustments>,
       /// Hue rotation in OkLCh, −180..180 degrees, as the global `hue`.
       #[serde(skip_serializing_if = "is_zero_f32")] pub hue: f32,
       #[serde(skip_serializing_if = "Option::is_none")] pub black_and_white: Option<BlackAndWhite>,
       #[serde(skip_serializing_if = "Vec::is_empty")] pub point_colours: Vec<PointColour>,
       #[serde(skip_serializing_if = "Option::is_none")] pub grading: Option<ColorGrading>,
       #[serde(skip_serializing_if = "Option::is_none")] pub lut: Option<LutRef>,
       /// 0..1; meaningful only with `lut`. Defaults to 1.0, as the global one does.
       #[serde(default = "one", skip_serializing_if = "is_one")] pub lut_intensity: f32,
       #[serde(skip_serializing_if = "Option::is_none")] pub looks: Option<LookEffects>,
       #[serde(skip_serializing_if = "Option::is_none")] pub vignette: Option<Vignette>,
       #[serde(skip_serializing_if = "Option::is_none")] pub grain: Option<FilmGrain>,
   }
   ```

   The types are the ones `AdjustmentRecipe` already uses for the same tools; reuse them, do not
   copy them. `Default` must give `lut_intensity: 1.0` (write `impl Default` by hand if the derive
   cannot). `MaskLayer::is_identity` is true when every member is at rest, judged the way
   `AdjustmentRecipe::is_identity` judges the global member (`is_none_or(|c| c.is_identity())` and
   so on; `black_and_white` active whenever `Some`; `lut` inactive when `None` or intensity 0;
   `hue` 0; `point_colours` empty).
4. **`Mask::is_identity`** becomes `!enabled || opacity <= 0.0 || (adjustments.is_zero() &&
   detail.is_zero() && layer.is_identity())`.
5. **This step does not render the layer.** ML-2 does. A mask whose only non-identity part is its
   layer compiles and covers, and changes no pixel yet. Do not add a test that asserts that, since
   ML-2 will change it.
6. **Version 4.** `CURRENT_RECIPE_VERSION` becomes 4, `AdjustmentRecipe::default()` writes 4, and
   `editHistory.ts`'s initial recipe says 4. A v1–v3 sidecar loads unchanged and is saved back at 4,
   as v1/v2 sidecars already are.
7. **Presets and batches still carry no masks.** They already clear `masks`; the layer goes with
   the mask. Do not change that code; the test below proves it.
8. **The front end must not drop a layer.** `normaliseMask` in `Edit.vue` rebuilds a mask field by
   field, so today it would silently strip `layer` and the new `LocalDetail` fields from a v4
   sidecar on the next save. Make it carry `layer` through unchanged when present (omit it when
   absent), and spread `detail` as it already does so the new fields survive. Nothing in the
   screen can create a layer yet; that is ML-3.

### Change

- **`crates/rollchrome-core/src/media/edit/masks.rs`** — design points 1–4; the module comment's
  "How a mask adjusts" paragraph updated to say a mask now also stores a layer (rendered from ML-2,
  see the plan) and that brightness and noise reduction/sharpening settings are local.
- **`crates/rollchrome-core/src/media/edit/detail.rs`** — `combine_detail`, design point 2.
- **`crates/rollchrome-core/src/media/edit/pipeline.rs`** — default version 4; brightness local
  (design point 1) in `LinearParams` and the stage flags.
- **`crates/rollchrome-core/src/media/edit/preview.rs`** — only what brightness needs to run the
  same way here as in export, if anything. The local-detail cache key must include the new
  `LocalDetail` fields (it holds the combined `Detail`, so it should already; confirm and say so).
- **`crates/rollchrome-core/src/tools/edit.rs`** — `CURRENT_RECIPE_VERSION = 4`.
- **`crates/rollchrome-core/tests/tools_tests.rs`** — **the one existing test you may change**:
  `a_recipe_version_four_is_refused_as_unsupported` becomes
  `a_recipe_version_five_is_refused_as_unsupported`, writing `"version": 5`, expecting
  `"unsupported sidecar version 5"`, with its comment saying version 4 (mask layers, ML-1) is
  current. Its claim — the first version this build does not know is refused — is unchanged.
  Any other existing test that fails is reported, not edited (G7).
- **`crates/rollchrome-core/tests/mask_layer_tests.rs`** — new; the thirteen tests under
  *Acceptance*.
- **`frontend/rollchrome/src/api.ts`** — `MaskLayer` (every member optional), `Mask.layer?`,
  `LocalAdjustments.brightness?`, the six new `LocalDetail` members, all mirroring the Rust names.
- **`frontend/rollchrome/src/views/Edit.vue`** — `normaliseMask` only (design point 8), and
  `ZERO_LOCAL` / `ZERO_LOCAL_DETAIL` if they need the new keys for that.
- **`frontend/rollchrome/src/editHistory.ts`** — initial version 4.
- **`frontend/rollchrome/scripts/check-masks.mjs`** — **add** one assertion, changing none:
  a recipe opened from a stub sidecar whose mask carries a `layer` (a curve and a LUT ref) and
  `detail.noise_luminance: 20` reaches the save payload with both intact.
- **`docs/rollchrome/mask-layers-plan.md`** — status line: ML-1 reported. **`CLAUDE.md`** — the
  test counts in **Gates**.

### Do not touch

- `SPECIFICATION.md` (G9). `media/develop/**`, `media/looks/**` (the Develop looks), `segment.rs`.
- What `apply_detail`, the HSL/curves/grading/LUT/looks/vignette/grain code computes. No rendering
  of `MaskLayer` (that is ML-2). No screen change beyond `normaliseMask` (that is ML-3).
- `MASK_LIMIT` and `check-masks.mjs`'s assertion that the limit is 4 — ML-3 moves both to 8.
- Every existing assertion and every budget, apart from the one test named above (G7).
- No new dependency (G8). No refactor of `CompiledMasks` beyond what brightness needs (G11).

### Acceptance

- [x] `rollchrome-core` gains exactly these thirteen tests, in `tests/mask_layer_tests.rs`:
  1. `a_v3_recipe_renders_the_same_bytes_after_the_model_change` — a v3 recipe with four masks
     (linear, radial, brush, luminance range) using every one of the fourteen existing local values
     between them, plus global curves, HSL, grading and a LUT, rendered through `apply_recipe` at
     8-bit and 16-bit; the SHA-256 of each output equals a literal **generated by running the same
     recipe on `main` before your change**. Say in the Report which commit you generated them on.
  2. `a_v3_sidecar_loads_unchanged_and_is_saved_back_at_version_4`
  3. `an_absent_layer_is_not_written_to_the_sidecar` — the saved JSON of a mask with no layer and
     no new detail fields has no `layer` key and no new `detail` keys.
  4. `every_layer_field_round_trips_through_a_sidecar` — all eleven members set to non-default
     values, saved, loaded, equal.
  5. `each_layer_field_alone_makes_a_mask_active` — for each of the eleven members in turn (and
     `lut` with intensity > 0), a mask with only that member set is not identity.
  6. `a_layer_at_rest_leaves_the_mask_identity` — identity curves, identity HSL, identity grading,
     a LUT at intensity 0, a vignette and grain at amount 0, looks at rest: identity.
  7. `masks_with_layers_are_never_saved_into_a_preset_or_applied_by_batch`
  8. `local_brightness_at_full_coverage_equals_global_brightness` — within 1 level, export and preview.
  9. `local_brightness_acts_only_where_the_mask_covers` — uncovered pixels byte-identical to the
     render without the mask.
  10. `full_coverage_local_noise_reduction_equals_global_noise_reduction` — luminance and colour,
      within 1 level.
  11. `local_sharpen_amount_and_legacy_sharpness_add` — global 30 + `sharpness` 20 + `sharpen_amount`
      15 equals global amount 75, within 1 level.
  12. `a_local_sharpen_radius_replaces_the_global_one_inside_the_mask` — at full coverage, equals the
      global render with that radius, within 1 level.
  13. `local_hot_pixel_removal_acts_only_where_the_mask_covers`
- [x] Each test can fail for the reason its name gives. For test 1, temporarily change
  `combine_detail`'s `× 1.5` to `× 1.6`, confirm it fails, revert, and say so in the Report.
- [x] `a_recipe_version_four_is_refused_as_unsupported` renamed and changed exactly as *Change*
  says, and no other existing test changed, skipped or deleted.
- [x] Counts (the numbers `CLAUDE.md` gives today; report the **before** you measure as well):
  `rollchrome-core` 569 → 582; with `apple-raw` 580 → 593; with `film` 593 → 606; with
  `film,film-ql` 607 → 620; workspace 1283 → 1296. `phototools-core` 546, `phototools-desktop` 26,
  `rollchrome-desktop` 32, `rollchrome-cli` 8 unchanged.
- [x] `check:masks` gains one assertion and passes; every other Rollchrome check passes unchanged.
- [x] No `todo!()`, bare lock `unwrap()` or swallowed error on a shipped path (G10); no logic in a
  binary (G1); `rollchrome-core` passes alone (G2).

### Gates

Run `. "$HOME/.cargo/env"` first. Use `--no-fail-fast` on every `cargo test`, so the counts are
complete. Run on mains power.

```sh
cargo fmt --all --check                                                   # clean
cargo clippy --workspace --all-targets -- -D warnings                     # clean
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings  # clean
cargo build --workspace
cargo test --no-fail-fast --workspace                                     # 1296 (6 ignored)
cargo test --no-fail-fast -p phototools-core                              # 546
cargo test --no-fail-fast -p rollchrome-core                              # 582
cargo test --no-fail-fast -p rollchrome-core --features apple-raw         # 593
cargo test --no-fail-fast -p rollchrome-core --features film              # 606 (4 ignored)
cargo test --no-fail-fast -p rollchrome-core --features film,film-ql      # 620 (4 ignored)
cargo test --no-fail-fast -p phototools-desktop                           # 26
cargo test --no-fail-fast -p rollchrome-desktop                           # 32
cargo test --no-fail-fast -p rollchrome-cli                               # 8
npm --prefix frontend/shared run build
npm --prefix frontend/shared run check:shape
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
npm --prefix frontend/rollchrome run check:edit
npm --prefix frontend/rollchrome run check:bulk-lut
npm --prefix frontend/rollchrome run check:develop
npm --prefix frontend/rollchrome run check:viewing
npm --prefix frontend/rollchrome run check:colour
npm --prefix frontend/rollchrome run check:history
npm --prefix frontend/rollchrome run check:versions
npm --prefix frontend/rollchrome run check:detail
npm --prefix frontend/rollchrome run check:export
npm --prefix frontend/rollchrome run check:point
npm --prefix frontend/rollchrome run check:masks
npm --prefix frontend/rollchrome run check:local-detail
npm --prefix frontend/rollchrome run check:object
npm --prefix frontend/rollchrome run check:people
npm --prefix frontend/rollchrome run check:shell
npm --prefix frontend/rollchrome run check:edit-layout
npm --prefix frontend/rollchrome run check:strip
npm --prefix frontend/rollchrome run check:edit-folder
npm --prefix frontend/rollchrome run check:batch-layout
```

### Report back

In **Report** below: what you did; anything that deviates from this brief, and why; **every file
changed and why, including any change this brief does not list**; the **actual output** of every
gate — counts and failures, never just "passed"; and anything you could not verify, said plainly.
Use the exact test names. Do not change product behaviour to get a check through, and do not shape
a stub to produce the answer a check wants. Name a commit only if `git cat-file -t` confirms it
exists. Do not tick the acceptance boxes; the review does that.

---

## Report

**Branch:** `PabloGTUOC/ml-1` (cut from `main` at `9a31efc`, confirmed via `git cat-file -t 9a31efc` → `commit`).
**Power state:** `pmset -g batt` reported `Battery Power` throughout the run (76% discharging at start, 37% discharging at end); all gates were run anyway and passed.

### What was done

- Added `brightness: f32` to `LocalAdjustments` (with `add_scaled`, `is_zero`, and `CompiledMasks::touches_brightness`) and wired it into both the export pipeline (`LinearParams`, `StageFlags` in `pipeline.rs`) and the preview pipeline (`PixelParams::with_local` and `render_rgba_frame_masked_with_base` in `preview.rs`) so a mask carrying brightness alone runs the brightness stage where it covers while leaving uncovered pixels byte-identical.
- Extended `LocalDetail` with `noise_luminance`, `noise_colour`, `sharpen_amount`, `sharpen_radius`, `sharpen_masking`, and `hot_pixels` (all `#[serde(default)]` with `skip_serializing_if` so defaults are omitted on save, and all checked by `LocalDetail::is_zero`). Updated `combine_detail` to add noise reduction (clamped 0..100), add `sharpness.max(0.0) * 1.5 + sharpen_amount` (clamped 0..150), replace `sharpen_radius`/`sharpen_masking` when `Some`, and OR `hot_pixels`.
- Confirmed `PreviewSession::local_detail_cache` (`preview.rs`) stores `(Detail, Option<Geometry>, Arc<LinearBuffer>)` and checks `d == &combined && g == &geom_opt_cloned`; because `Detail` derives `PartialEq` over all 9 fields and `combined` comes from `combine_detail`, all six new `LocalDetail` fields are already part of the cache key without modifying the cache structure.
- Added `MaskLayer` with all 11 fields (`curves`, `hsl`, `hue`, `black_and_white`, `point_colours`, `grading`, `lut`, `lut_intensity` defaulting to `1.0`, `looks`, `vignette`, `grain`), hand-written `Default`, `MaskLayer::is_identity` matching `AdjustmentRecipe::is_identity`, `Mask.layer` (`#[serde(default, skip_serializing_if = "MaskLayer::is_identity")]`), and updated `Mask::is_identity` to include `self.layer.is_identity()`. `MaskLayer` is stored only (rendering deferred to ML-2).
- Raised `CURRENT_RECIPE_VERSION` to `4` in `tools/edit.rs`, `AdjustmentRecipe::default()` in `pipeline.rs`, and `EditHistory`'s initial recipe in `editHistory.ts`.
- Renamed `a_recipe_version_four_is_refused_as_unsupported` to `a_recipe_version_five_is_refused_as_unsupported` in `tests/tools_tests.rs`.
- Added the thirteen acceptance tests in `crates/rollchrome-core/tests/mask_layer_tests.rs`.
- Updated Rollchrome TypeScript types (`api.ts`), preserved `layer` and all six new `LocalDetail` fields through `normaliseMask` and `cleanRecipeForSave` in `Edit.vue`, and added assertion 15 to `check-masks.mjs`.
- Updated `docs/rollchrome/mask-layers-plan.md` status line and `CLAUDE.md` gate counts.

### Files changed and why

- `crates/rollchrome-core/src/media/edit/masks.rs` — added `LocalAdjustments::brightness`, six `LocalDetail` fields, `MaskLayer` + `Default` + `is_identity`, `Mask::layer` + updated `Mask::is_identity`, `CompiledMasks::touches_brightness`, updated module comment and unit-test `Mask` literal.
- `crates/rollchrome-core/src/media/edit/mod.rs` — re-exported `MaskLayer` alongside `Mask`, `LocalAdjustments`, `LocalDetail` (not listed explicitly in *Change*, added for consistent public API).
- `crates/rollchrome-core/src/media/edit/detail.rs` — updated `combine_detail` for noise reduction, `sharpen_amount`, `sharpen_radius`, `sharpen_masking`, and `hot_pixels`.
- `crates/rollchrome-core/src/media/edit/pipeline.rs` — `AdjustmentRecipe::default()` version `4`; local brightness in `LinearParams` and `StageFlags`.
- `crates/rollchrome-core/src/media/edit/preview.rs` — local brightness in `PixelParams` (`has_brightness`, `with_local`) and `render_rgba_frame_masked_with_base` (`touches_brightness`).
- `crates/rollchrome-core/src/tools/edit.rs` — `CURRENT_RECIPE_VERSION = 4` and comment update.
- `crates/rollchrome-core/tests/tools_tests.rs` — renamed `a_recipe_version_four_is_refused_as_unsupported` → `a_recipe_version_five_is_refused_as_unsupported`; updated 2 version assertions and 1 `Mask` literal (see Deviations).
- `crates/rollchrome-core/tests/mask_layer_tests.rs` — new integration test file containing all 13 acceptance tests.
- `crates/rollchrome-core/src/media/segment.rs`, `crates/rollchrome-core/src/tools/presets.rs`, `crates/rollchrome-core/tests/bulk_edit_tests.rs`, `crates/rollchrome-core/tests/local_detail_tests.rs`, `crates/rollchrome-core/tests/mask_component_tests.rs`, `crates/rollchrome-core/tests/media_tests.rs`, `crates/rollchrome-core/tests/object_mask_tests.rs`, `crates/rollchrome-desktop/tests/local_tools.rs` — added `layer: Default::default()` to existing test `Mask` struct literals (and `..Default::default()` to one `LocalDetail` literal; one version assertion in `media_tests.rs`; see Deviations).
- `frontend/rollchrome/src/api.ts` — added `MaskLayer`, `Mask.layer?`, `LocalAdjustments.brightness?`, and the six new `LocalDetail` fields.
- `frontend/rollchrome/src/views/Edit.vue` — preserved `layer` in `normaliseMask`, updated `cleanRecipeForSave` to check all six new `LocalDetail` fields before dropping `m.detail`, and narrowed `setMaskDetail`'s key parameter to `Exclude<keyof LocalDetail, 'hot_pixels'>` so `vue-tsc` compiles cleanly with boolean `hot_pixels`.
- `frontend/rollchrome/src/editHistory.ts` — initial recipe version `4`.
- `frontend/rollchrome/scripts/check-masks.mjs` — added assertion 15 verifying a stub v4 sidecar mask carrying `layer` (curve + LUT ref) and `detail.noise_luminance: 20` reaches the save payload intact, and a fresh mask omits `layer`.
- `docs/rollchrome/mask-layers-plan.md` — status line updated to `ML-1 reported`.
- `CLAUDE.md` — updated Rust test counts under **Gates**.

### Deviations (all architect-authorised)

1. **Branch name:** committed on the worktree's existing branch `PabloGTUOC/ml-1` instead of creating a new `ml-1` branch.
2. **Three existing version assertions:** replaced literal `3` with `rollchrome_core::tools::CURRENT_RECIPE_VERSION` (without renaming or altering anything else in those tests):
   - `crates/rollchrome-core/tests/tools_tests.rs:178` (`a_v1_sidecar_saved_again_is_written_as_the_current_version`)
   - `crates/rollchrome-core/tests/tools_tests.rs:289` (`f3_rename_carries_masks_in_the_sidecar`)
   - `crates/rollchrome-core/tests/media_tests.rs:2323` (`a_v2_sidecar_loads_with_no_masks_and_masks_round_trip_in_v3`)
3. **Existing struct literals in tests / `#[cfg(test)]`:** added `layer: Default::default()` (or `layer: MaskLayer::default()` in `masks.rs`) to **32** existing `Mask` literals across 10 files (`masks.rs`: 1, `segment.rs:1451` (`#[cfg(test)]`): 1, `presets.rs`: 1, `bulk_edit_tests.rs`: 1, `tools_tests.rs`: 1, `mask_component_tests.rs`: 2, `local_detail_tests.rs`: 11, `object_mask_tests.rs`: 6, `media_tests.rs`: 7, `rollchrome-desktop/tests/local_tools.rs`: 1), plus `..Default::default()` to **1** `LocalDetail` literal in `crates/rollchrome-core/tests/local_detail_tests.rs:924`.
4. **`Edit.vue` save cleaning & type narrowing:** updated `cleanRecipeForSave` alongside `normaliseMask` so `m.detail` is dropped only when all 10 `LocalDetail` fields are at rest (otherwise `detail.noise_luminance: 20` was stripped on save), and narrowed `setMaskDetail` key type to `Exclude<keyof LocalDetail, 'hot_pixels'>` because `LocalDetail.hot_pixels` is `boolean`.

### Test 1 SHA-256 generation and fail-proof

- **Baseline commit:** `9a31efc` (`git cat-file -t 9a31efc` → `commit`), run with zero changes under `crates/rollchrome-core/src/`.
  - 8-bit SHA-256: `9e3cae7a9b01d77cbe9cbb31a6213a61d6d77fd6eec047b1eba24031eb5ce2af`
  - 16-bit SHA-256: `c6fa165f1b32ef54b8d5019329154e79c0906465ff78b2b58a49fc8a2721b2a1`
- **Fail-proof:** temporarily changed `local.sharpness.max(0.0) * 1.5` to `* 1.6` in `crates/rollchrome-core/src/media/edit/detail.rs` and ran `cargo test -p rollchrome-core --test mask_layer_tests a_v3_recipe_renders_the_same_bytes_after_the_model_change`:
  - Result: `FAILED. 0 passed; 1 failed` — 8-bit SHA-256 changed to `de853018df23f1f4f7771b5694b399e87e4d0a695fea7866da87735f1878b27b` (expected `9e3cae7a9b01d77cbe9cbb31a6213a61d6d77fd6eec047b1eba24031eb5ce2af`).
  - Reverted back to `* 1.5` before running all gates.

### Gate outputs

#### Rust gates (before → after)

| Gate | Before (`9a31efc`) | After (`PabloGTUOC/ml-1`) |
|---|---|---|
| `cargo fmt --all --check` | — | exit 0 (clean) |
| `cargo clippy --workspace --all-targets -- -D warnings` | — | exit 0 (clean) |
| `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings` | — | exit 0 (clean) |
| `cargo build --workspace` | — | exit 0 |
| `cargo test --no-fail-fast --workspace` | 1283 (6 ignored) | **1296 passed, 0 failed, 6 ignored** (exit 0) |
| `cargo test --no-fail-fast -p phototools-core` | 546 (0 ignored) | **546 passed, 0 failed, 0 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core` | 569 (1 ignored) | **582 passed, 0 failed, 1 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core --features apple-raw` | 580 (1 ignored) | **593 passed, 0 failed, 1 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core --features film` | 593 (4 ignored) | **606 passed, 0 failed, 4 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core --features film,film-ql` | 607 (4 ignored) | **620 passed, 0 failed, 4 ignored** (exit 0) |
| `cargo test --no-fail-fast -p phototools-desktop` | 26 (0 ignored) | **26 passed, 0 failed, 0 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-desktop` | 32 (0 ignored) | **32 passed, 0 failed, 0 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-cli` | 8 (0 ignored) | **8 passed, 0 failed, 0 ignored** (exit 0) |

New integration test target `crates/rollchrome-core/tests/mask_layer_tests.rs`: `13 passed; 0 failed; 0 ignored` (exact names: `a_v3_recipe_renders_the_same_bytes_after_the_model_change`, `a_v3_sidecar_loads_unchanged_and_is_saved_back_at_version_4`, `an_absent_layer_is_not_written_to_the_sidecar`, `every_layer_field_round_trips_through_a_sidecar`, `each_layer_field_alone_makes_a_mask_active`, `a_layer_at_rest_leaves_the_mask_identity`, `masks_with_layers_are_never_saved_into_a_preset_or_applied_by_batch`, `local_brightness_at_full_coverage_equals_global_brightness`, `local_brightness_acts_only_where_the_mask_covers`, `full_coverage_local_noise_reduction_equals_global_noise_reduction`, `local_sharpen_amount_and_legacy_sharpness_add`, `a_local_sharpen_radius_replaces_the_global_one_inside_the_mask`, `local_hot_pixel_removal_acts_only_where_the_mask_covers`).

#### Frontend gates

- `npm --prefix frontend/shared run build` — exit 0 (`tsc` clean)
- `npm --prefix frontend/shared run check:shape` — exit 0 (`56 files`, `0 violations`)
- `npm --prefix frontend/rollchrome run typecheck` — exit 0 (`vue-tsc --build --force` clean)
- `npm --prefix frontend/rollchrome run build` — exit 0 (`135 modules transformed`, built in 1.09s)
- `npm --prefix frontend/rollchrome run check:transport` — exit 0 (`42 files`, clean)
- `npm --prefix frontend/rollchrome run check:edit` — exit 0 (`PASSED all checks`)
- `npm --prefix frontend/rollchrome run check:bulk-lut` — exit 0 (`PASSED cleanly`)
- `npm --prefix frontend/rollchrome run check:develop` — exit 0 (`58 checks verified`)
- `npm --prefix frontend/rollchrome run check:viewing` — exit 0 (`18 viewing requirements`)
- `npm --prefix frontend/rollchrome run check:colour` — exit 0 (`11 colour tool checks`)
- `npm --prefix frontend/rollchrome run check:history` — exit 0 (`16 / 16` assertions)
- `npm --prefix frontend/rollchrome run check:versions` — exit 0 (`14/14` assertions)
- `npm --prefix frontend/rollchrome run check:detail` — exit 0 (`13/13` assertions)
- `npm --prefix frontend/rollchrome run check:export` — exit 0 (`11 browser assertions, Failures: 0`)
- `npm --prefix frontend/rollchrome run check:point` — exit 0 (`11/11` assertions)
- `npm --prefix frontend/rollchrome run check:masks` — exit 0 (`15/15` assertions; before: `14/14`, +1 ML-1 assertion)
- `npm --prefix frontend/rollchrome run check:local-detail` — exit 0 (`8 assertions`)
- `npm --prefix frontend/rollchrome run check:object` — exit 0 (`15 assertions, 0 failures`)
- `npm --prefix frontend/rollchrome run check:people` — exit 0 (`7/7` assertions)
- `npm --prefix frontend/rollchrome run check:shell` — exit 0 (`154 assertions`)
- `npm --prefix frontend/rollchrome run check:edit-layout` — exit 0 (`135 assertions`)
- `npm --prefix frontend/rollchrome run check:strip` — exit 0 (`72 assertions`)
- `npm --prefix frontend/rollchrome run check:edit-folder` — exit 0 (`42 assertions`)
- `npm --prefix frontend/rollchrome run check:batch-layout` — exit 0 (`64 assertions`)

### Unverified / Notes

- All gates ran on **Battery Power** rather than mains power (`pmset -g batt`: 76% → 37% discharging); no timing budgets failed.
- `Edit.vue`'s `createIdentityRecipe` (line 568) still writes `version: 2` (untouched because not in the brief; `save_recipe` normalises saved sidecars to `CURRENT_RECIPE_VERSION = 4`).
- `MaskLayer` rendering is intentionally not implemented in ML-1 (scheduled for ML-2).

---

## Review

*Written by the architect, after re-running the gates on the branch.*

**Approved** (2026-12-20), on `PabloGTUOC/ml-1` at `201ff81`.

What was checked:

1. **Gates re-run on the branch**, not read from the report (on battery, as the report says):
   `fmt`, both `clippy` runs and `build` clean; workspace 1296 passed / 6 ignored;
   `phototools-core` 546; `rollchrome-core` 582 (1 ignored); `apple-raw` 593 (1 ignored); `film`
   606 (4 ignored); `film,film-ql` 620 (4 ignored); `phototools-desktop` 26; `rollchrome-desktop`
   32; `rollchrome-cli` 8 — every number the brief expected. Front end: shared build and
   `check:shape`, Rollchrome typecheck, build and `check:transport` clean, and all nineteen
   Rollchrome browser checks pass (`check:masks` 15/15, the others at their previous counts).
2. **Tests (G7).** 13 new tests in `mask_layer_tests.rs`, names as briefed. The one renamed test
   (version four → five) and the three version literals → `CURRENT_RECIPE_VERSION` are exactly the
   changes the brief and the architect's answer allowed; the 32 `layer: Default::default()` lines
   and one `..Default::default()` in test literals change no claim. No assertion loosened, no
   `#[ignore]` added, no test removed.
3. **The byte-identity promise, beyond the brief's test.** Test 1 covers export only, but the
   preview's `PixelParams::with_local` was restructured for brightness. A throwaway reviewer test
   (not committed) rendered six v3 recipes — the regression recipe, and variants with global
   brightness on/off, global contrast on/off and a local contrast cancelling the global — through
   `PreviewSession` at Drag and Settle, 8- and 16-bit, on `main` and on the branch: all 24 SHA-256s
   identical.
4. **The diff.** `combine_detail` does what design point 2 says (adds and clamps, radius and masking
   replace, hot pixels OR). `MaskLayer` matches design point 3 including `lut_intensity` defaulting
   to 1.0 and `is_identity` judged as the global recipe judges it. Brightness reaches both pipelines
   with a `touches_brightness` flag so a mask-only brightness runs the stage. Version 4 in core, the
   default recipe and `editHistory.ts`. `normaliseMask` and `cleanRecipeForSave` keep the layer and
   the new detail fields. No logic in a binary, no new dependency, no `unwrap` on a shipped path.
   Out-of-list changes, all justified in the report: `mod.rs` re-exports `MaskLayer`;
   `setMaskDetail`'s key type excludes the boolean `hot_pixels`.

Left for later, not defects of this step: `Edit.vue`'s `createIdentityRecipe` still says version 2
(core normalises on save; ML-3 touches that file and can tidy it).
