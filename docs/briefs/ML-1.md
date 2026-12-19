# `ML-1` · The mask layer in the model

> **Status:** briefed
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

- [ ] `rollchrome-core` gains exactly these thirteen tests, in `tests/mask_layer_tests.rs`:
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
- [ ] Each test can fail for the reason its name gives. For test 1, temporarily change
  `combine_detail`'s `× 1.5` to `× 1.6`, confirm it fails, revert, and say so in the Report.
- [ ] `a_recipe_version_four_is_refused_as_unsupported` renamed and changed exactly as *Change*
  says, and no other existing test changed, skipped or deleted.
- [ ] Counts (the numbers `CLAUDE.md` gives today; report the **before** you measure as well):
  `rollchrome-core` 569 → 582; with `apple-raw` 580 → 593; with `film` 593 → 606; with
  `film,film-ql` 607 → 620; workspace 1283 → 1296. `phototools-core` 546, `phototools-desktop` 26,
  `rollchrome-desktop` 32, `rollchrome-cli` 8 unchanged.
- [ ] `check:masks` gains one assertion and passes; every other Rollchrome check passes unchanged.
- [ ] No `todo!()`, bare lock `unwrap()` or swallowed error on a shipped path (G10); no logic in a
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

*Written by the implementer.*

---

## Review

*Written by the architect, after re-running the gates on the branch.*
