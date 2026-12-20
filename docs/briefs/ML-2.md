# `ML-2` · Rendering mask layers

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/mask-layers-plan.md`](../rollchrome/mask-layers-plan.md), step `ML-2` · **Branch:** `ml-2`, cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

### Read first

- `CLAUDE.md` — **Ground rules** (G1–G11) and **Gates**.
- `docs/rollchrome/mask-layers-plan.md`, all of it, and `docs/briefs/ML-1.md` (what the previous
  step built: `MaskLayer`, sidecar version 4).
- `crates/rollchrome-core/src/media/edit/masks.rs`: `MaskLayer`, `Mask`, `CompiledMask`,
  `CompiledMasks` (`compile`, `active_masks`, `row`, `local_at`, `weight`), `blend_local_detail`.
- **The two pipelines, which must give the same picture:**
  - export — `pipeline.rs`: `apply_recipe_with_orientation`, `apply_adjustments_masked_with_base`
    (linear stages incl. HSL, point colour, B&W), then `vignette::apply_vignette`,
    `looks::apply_looks_linear`, then `to_rgb8/16_with_lut_curves_grading_and_grain` (curves →
    grading → LUT → grain in display space);
  - preview — `preview.rs`: `PreviewSession::render` and `render_rgba_frame_masked_with_base`, one
    fused per-pixel loop: pass 1 linear (tone, HSL/points, vignette, bloom, tone mapper), pass 2
    display (curves, grading, LUT, grain, packing). The bloom is built up front by
    `looks::build_combined_bloom_with_gains`.
- `curves.rs` (`ToneCurvesTable`), `hsl.rs` (`CompiledHslTable::from_recipe_with_bw`),
  `point_colour.rs` (`CompiledPointColours`), `grading.rs` (`CompiledGradingTable`), `lut.rs`
  (`Lut::sample`), `vignette.rs` (`compile`, `gain_with_v`), `grain.rs` (`compile`,
  `sample_delta_*`), `looks.rs`.
- `crates/rollchrome-core/src/tools/lut_library.rs` (`resolve_recipe_lut`),
  `tools/edit.rs` (the export functions and `render_and_write`),
  `automation/mod.rs` (its `export`), `crates/rollchrome-desktop/src/commands/edit.rs`
  (`render_preview_impl`, `export_edited_image_with_options_impl`), `crates/rollchrome-desktop/src/lib.rs`
  (`render_preview`).
- `crates/rollchrome-core/tests/mask_layer_tests.rs` and `local_detail_tests.rs`: the test patterns.

### Goal

ML-1 gave each mask a `layer` holding the tools a mask could not use before — tone curve, HSL, hue,
black & white, point colour, colour grading, LUT, looks, vignette, grain — but nothing renders it
yet. **This step renders it, identically in the preview and the export.** After it, a mask with a
LUT applies that LUT inside the mask; ML-3 then lets the owner set these from the normal tools.

The owner's decisions this follows: a mask's tools act **on top of** the global result inside the
mask (D1); there is **no speed budget** for masks that use them — measured and reported, not
asserted (D2); looks, vignette and grain are local too (D3, D5); up to **eight** masks (D4).

### The design, which is not optional

1. **A layer is applied to the picture as it stands at that stage, and blended by the mask's
   weight.** With `c` the pixel as the global stage (and any earlier mask) left it, and `w` the
   mask's weight at that pixel: `c ← c + w × (L(c) − c)`, where `L` is the mask's own stage. Masks
   apply in list order, each over the result of the one before.
2. **The weight is exactly the one the mask's sliders use.** Same shape, invert, opacity, strokes,
   components, and for range masks the same base pixel (`base` when local detail made a composite,
   as RP-11b decided). Refactor so that `local_at` and the layer code read weights from **one**
   function on `CompiledMasks` (for example `weights_at(x, y, r, g, b, out: &mut [f32])`) — two
   copies of the weight arithmetic would drift apart. `local_at`'s results must not change: the
   ML-1 test `a_v3_recipe_renders_the_same_bytes_after_the_model_change` must pass **unchanged**.
3. **Where each tool group sits**, each at the position of its global counterpart, each group
   blended once (chain the group's tools, then blend):
   - **linear colour**: after the global HSL / point colour / B&W — the mask's hue + HSL + B&W
     (one `CompiledHslTable::from_recipe_with_bw`) and its point colours (ignored when its
     `black_and_white` is set, as the global code ignores them);
   - **vignette**: after the global vignette — the mask's vignette gain;
   - **looks**: after the global looks — the mask's bloom added × `w`, and its tone mapper blended
     by `w`. The bloom is built the way each pipeline builds the global one: the export from the
     buffer as it stands at that point, the preview with `build_combined_bloom_with_gains` from the
     same input and gains it uses for the global bloom, with the mask's `LookEffects`;
   - **display colour**: after the global curves → grading → LUT — the mask's curves → grading →
     LUT at its `lut_intensity`;
   - **grain**: after the global grain — the mask's grain delta × `w`, compiled with the seed
     `format!("{source_sha256}:{mask_id}")` so that a mask's grain does not repeat the global
     grain's pattern.
4. **One implementation per tool group, both pipelines call it.** Put a `CompiledLayer` (built once
   per render from a mask's `MaskLayer`, the frame size, the seed and the mask's LUT) in a new
   `media/edit/layers.rs`, with per-pixel methods for each group. The export and the preview call
   the same methods, so they cannot disagree on arithmetic.
5. **Nothing changes for a mask whose layer is at rest.** No `CompiledLayer` is built for it, no
   per-pixel layer work runs, and a recipe whose masks all have identity layers takes the code path
   it takes today. A pixel whose weight is 0 for every layered mask takes exactly the global
   arithmetic (byte-identical).
6. **LUTs.** A mask's LUT is resolved from the library by SHA-256 like the global one.
   - In `lut_library.rs`: `pub struct MaskLuts` (the parsed LUTs by SHA-256) and
     `pub fn resolve_mask_luts(library_dir: &Path, recipe: &AdjustmentRecipe) -> Result<MaskLuts, Error>`
     for every **enabled** mask whose layer has a LUT at intensity > 0. A missing one is
     `Error::Refused("LUT '<name>' used by mask '<mask name>' is no longer in the library")`.
   - Rendering validates, like `validate_lut` does for the global one: a layered mask whose LUT is
     not in the `MaskLuts` passed, or whose SHA-256 does not match, is refused with an error naming
     the mask — **never silently skipped**.
   - New entry points, the old ones delegating with an empty `MaskLuts`, so no existing caller or
     test changes: `apply_recipe_with_mask_luts(image, recipe, lut, mask_luts, orientation)` and
     `PreviewSession::render_with_mask_luts(recipe, lut, mask_luts, stage)`.
   - The export functions in `tools/edit.rs` that take `lut: Option<&Lut>` (and `render_and_write`)
     gain a `mask_luts: &MaskLuts` parameter. Existing callers and tests of those functions get
     `&MaskLuts::default()` added and nothing else.
   - Callers that resolve the global LUT resolve the mask LUTs next to it with `resolve_mask_luts`:
     the desktop's `render_preview_impl` and `export_edited_image_with_options_impl` (passing them
     through `lib.rs`'s `render_preview`), and `automation::export`. Batch (`bulk_edit`) strips
     masks and does not change.
7. **Previews and exports agree** within ΔE ≤ 1.5 for layered masks without looks. With looks the
   preview's bloom is the same approximation the global one already makes; use the tolerance the
   existing global-looks export/preview test uses, and name that test in the Report.

### Change

- **New `crates/rollchrome-core/src/media/edit/layers.rs`** — `CompiledLayer` and its per-group
  methods (design 3–5). Module comment: why a layer is blended per stage rather than rendered as a
  second frame (the plan's decision 1), and why the grain seed includes the mask id.
- **`masks.rs`** — the single weights function (design 2), `local_at` built on it; the module
  comment's sentence "rendered from ML-2" now says rendered.
- **`pipeline.rs`** — `apply_recipe_with_mask_luts`, layer validation, the layer stages in the
  export order.
- **`preview.rs`** — `render_with_mask_luts`, the layer stages inside the fused loop (weights
  computed once per pixel in pass 1 and kept for pass 2, no heap allocation per pixel).
- **`looks.rs`, `vignette.rs`, `grain.rs`** — only what the layer needs to call them per mask (for
  example a bloom added with a per-pixel weight). What they compute for the global tool does not
  change.
- **`tools/lut_library.rs`** — `MaskLuts`, `resolve_mask_luts`. **`tools/edit.rs`** — the
  `mask_luts` parameter. **`automation/mod.rs`** — resolve and pass.
- **`crates/rollchrome-desktop/src/commands/edit.rs`, `src/lib.rs`** — resolve and pass (G1: the
  resolving is the core function; the desktop only calls it).
- **New `crates/rollchrome-core/tests/mask_layer_render_tests.rs`** — the thirteen tests below.
- **`crates/rollchrome-desktop/tests/`** — one test, below.
- **`docs/rollchrome/mask-layers-plan.md`** — status line, and an "As built" note under ML-2 for
  anything that departs from this brief. **`CLAUDE.md`** — the counts in **Gates**.

### Do not touch

- `SPECIFICATION.md` (G9). `media/develop/**`, `media/looks/**` (Develop's film looks), `segment.rs`.
- The front end. Nothing in `frontend/` changes in this step (ML-3 builds the screen).
- What the global tools compute; `local_at`'s results; the RP-11b local-detail frames.
- Every existing assertion and timing budget, including `benchmark_edit_preview` (G7). The only
  change allowed in existing tests is adding `&MaskLuts::default()` to calls of the export
  functions whose signature design 6 changes; list each in the Report.
- No new dependency (G8). No speed budget for layered masks (D2): do not add one.

### Acceptance

- [x] `rollchrome-core` gains exactly these tests, in `tests/mask_layer_render_tests.rs`. Unless
  a test says otherwise, it checks the export **and** the preview (Drag and Settle), 8-bit and
  16-bit, and "within N levels" means the largest channel difference over the frame:
  1. `a_pixel_no_mask_covers_takes_exactly_the_global_arithmetic` — a left-half mask carrying
     every layer tool; pixels clear of its feather are byte-identical to the render without it.
  2. `full_coverage_layer_equals_the_same_tool_applied_globally` — for each of curves, HSL, hue,
     B&W, point colour, grading, LUT (intensity 0.7), vignette and looks (glow), a full-coverage
     mask carrying only that tool on an otherwise identity recipe equals the same tool set globally,
     within 1 level (looks: the existing global-looks tolerance). A failure names the tool.
  3. `a_mask_grain_acts_only_where_it_covers_and_matches_global_strength` — outside the mask
     byte-identical; inside, the standard deviation of (grained − ungrained) within 10 % of the same
     grain set globally; and its pattern is not the global one (correlation with the global grain's
     pattern below 0.5).
  4. `half_opacity_blends_halfway_between_below_and_the_layer` — with a LUT, within 1 level of the
     mean of the render without the mask and the render at full opacity.
  5. `masks_stack_in_list_order` — two full-coverage masks whose tools do not commute (a LUT and
     a curve): A then B differs from B then A, and A then B equals the same two tools applied in
     that order (within 2 levels).
  6. `a_layer_acts_on_top_of_the_global_settings` — global LUT X and a full-coverage mask LUT Y:
     equals Y applied to the render with X alone (within 2 levels), and differs from Y alone.
  7. `a_mask_lut_missing_from_the_library_is_refused_naming_the_mask` — through `resolve_mask_luts`
     on a temporary library; the error contains the LUT's and the mask's names.
  8. `a_mask_lut_not_passed_or_with_the_wrong_hash_is_refused_naming_the_mask` — rendering refuses
     both, export and preview; nothing is rendered without the LUT.
  9. `export_matches_preview_with_eight_layered_masks` — eight masks of different kinds (linear,
     radial, brush, luminance range, colour range, and three more), each with a different
     combination of layer tools and none with looks: ΔE ≤ 1.5 (the ED-16 pattern); then with one
     look added, the tolerance from design 7.
  10. `layered_masks_follow_a_crop_and_a_rotation`
  11. `a_range_mask_does_not_move_with_its_own_layer` — a luminance-range mask whose curve lifts
      what it covers selects the same pixels with the curve at rest and at full strength.
  12. `a_disabled_or_transparent_mask_layer_changes_nothing` — `enabled: false`, and opacity 0:
      byte-identical to the render without the mask.
  13. `benchmark_layered_masks` — `#[ignore]`, run explicitly. A 6000 × 4000 synthetic frame through
      `PreviewSession`: p95 of Drag and Settle over 30 renders for 0, 1, 4 and 8 full-frame masks,
      each with a curve, HSL, grading, a 33³ LUT and a glow; prints the table, asserts nothing.
- [x] `rollchrome-desktop` gains `a_mask_lut_is_resolved_for_the_preview_and_a_missing_one_names_the_mask`.
- [x] Each test can fail for the reason its name gives. For test 1, temporarily make the layer
  blend use weight 1 everywhere; for test 11, temporarily read the composite instead of the base;
  confirm each fails, revert, and say so in the Report.
- [x] The ML-1 test `a_v3_recipe_renders_the_same_bytes_after_the_model_change` and
  `benchmark_edit_preview` pass unchanged.
- [x] Counts (measure the **before** yourself and report it): `rollchrome-core` 582 → 594 passing,
  ignored 1 → 2; `apple-raw` 593 → 605 (2 ignored); `film` 606 → 618 (5 ignored); `film,film-ql`
  620 → 632 (5 ignored); `rollchrome-desktop` 32 → 33; workspace 1296 → 1309 (7 ignored).
  `phototools-core` 546, `phototools-desktop` 26, `rollchrome-cli` 8 unchanged.
- [x] The benchmark's table in the Report, run in release on mains power
  (`cargo test --release -p rollchrome-core --test mask_layer_render_tests benchmark_layered_masks -- --ignored --nocapture`).
  If the Mac is on battery (`pmset -g batt`), run it anyway and say so next to the table.
- [x] No `todo!()`, bare lock `unwrap()` or swallowed error on a shipped path (G10); no logic in a
  binary (G1); `rollchrome-core` passes alone (G2).

### Gates

Run `. "$HOME/.cargo/env"` first. Use `--no-fail-fast` on every `cargo test`.

```sh
cargo fmt --all --check                                                   # clean
cargo clippy --workspace --all-targets -- -D warnings                     # clean
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings  # clean
cargo build --workspace
cargo test --no-fail-fast --workspace                                     # 1309 (7 ignored)
cargo test --no-fail-fast -p phototools-core                              # 546
cargo test --no-fail-fast -p rollchrome-core                              # 594 (2 ignored)
cargo test --no-fail-fast -p rollchrome-core --features apple-raw         # 605 (2 ignored)
cargo test --no-fail-fast -p rollchrome-core --features film              # 618 (5 ignored)
cargo test --no-fail-fast -p rollchrome-core --features film,film-ql      # 632 (5 ignored)
cargo test --no-fail-fast -p phototools-desktop                           # 26
cargo test --no-fail-fast -p rollchrome-desktop                           # 33
cargo test --no-fail-fast -p rollchrome-cli                               # 8
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:edit
npm --prefix frontend/rollchrome run check:masks
npm --prefix frontend/rollchrome run check:local-detail
npm --prefix frontend/rollchrome run check:export
```

### Report back

In **Report** below: what you did; anything that deviates from this brief, and why; **every file
changed and why, including any change this brief does not list**; the **actual output** of every
gate — counts and failures, never just "passed"; the benchmark table; the two fail-proofs; and
anything you could not verify, said plainly. Use the exact test names. Do not shape a test to
produce the answer it wants. Name a commit only if `git cat-file -t` confirms it exists. Do not
tick the acceptance boxes; the review does that.

---

## Report

**Branch:** `PabloGTUOC/ml-2` (cut from `main` at `e3d5e4a`, confirmed via `git cat-file -t e3d5e4a` → `commit`).

### What was done

- Added `MaskLuts` and `resolve_mask_luts` in `crates/rollchrome-core/src/tools/lut_library.rs` (re-exported from `tools` and `media::edit`), resolving every enabled mask's layer LUT (when `lut_intensity > 0.0`) by SHA-256 and refusing missing LUTs with `Error::Refused("LUT '<name>' used by mask '<mask name>' is no longer in the library")`.
- Refactored `CompiledMasks` in `crates/rollchrome-core/src/media/edit/masks.rs` so both `local_at` and mask-layer rendering read weights from one function (`CompiledMasks::weights_at`, paired with `local_from_weights`). Updated the `masks.rs` module and `MaskLayer` doc comments to reflect ML-2 rendering.
- Added `crates/rollchrome-core/src/media/edit/layers.rs` with `validate_mask_luts`, `CompiledLayer`, `CompiledLayers`, and `WeightPlanes` (`u16` interleaved per-pixel weights for post-linear export stages). Both export and preview call the exact same `CompiledLayer` per-group methods (`apply_linear_colour`, `apply_vignette_with_v`, `apply_looks`, `apply_display_colour`, `apply_grain_with_row`), blending once per group in list order (`c ← c + w × (L(c) − c)`) and skipping untouched layers/zero-weight pixels cleanly.
- Updated `grain::seed_from_source_sha256` so composite layer seeds (`"{source_sha256}:{mask_id}"`) hash the full string with FNV-1a instead of matching only the first 16 hex digits of `source_sha256` (which would otherwise collide with the global grain seed); pure-hex `source_sha256` inputs keep the exact existing `u64::from_str_radix` behaviour.
- Added `apply_recipe_with_mask_luts` in `pipeline.rs` (`apply_recipe_with_orientation` delegates with `&MaskLuts::default()`) and `PreviewSession::render_with_mask_luts` + `render_rgba_frame_masked_with_base_and_layers` in `preview.rs` (`render` and `render_rgba_frame_masked_with_base` delegate with `&MaskLuts::default()`). When no active mask has a non-identity layer, both pipelines take the untouched unlayered code path. In preview, weights are computed once per pixel in Pass 1 (reading `base` for range masks) and kept in a 64-pixel stack buffer (`[[f32; 8]; 64]`, row-scoped fallback above 8 masks) for Pass 2 with zero per-pixel heap allocation.
- Added `mask_luts: &MaskLuts` to `render_and_write`, `export_edited_image`, `export_edited_image_with_resolver`, `export_edited_image_with_options`, and `export_edited_image_with_options_with_resolver` in `tools/edit.rs`; resolved and passed mask LUTs in `automation::export` (`automation/mod.rs`) and desktop `render_preview_impl` / `export_edited_image_with_options_impl` (via `AppState::render_preview` in `rollchrome-desktop/src/lib.rs`, G1).
- Added the 13 acceptance tests (12 active + `#[ignore] benchmark_layered_masks`) in `crates/rollchrome-core/tests/mask_layer_render_tests.rs` and `a_mask_lut_is_resolved_for_the_preview_and_a_missing_one_names_the_mask` in `crates/rollchrome-desktop/tests/local_tools.rs`.
- Existing global-looks export/preview test referenced for design 7 tolerance: `glow_and_halation_decay_smoothly_and_scale_with_image_resolution` in `crates/rollchrome-core/tests/media_tests.rs` (mean channel difference ≤ 1.5 code values, matching the ED-16 pattern in `export_matches_preview_with_masks_within_delta_e_1_5`).

### Files changed and why

- `crates/rollchrome-core/src/media/edit/layers.rs` *(new)* — `validate_mask_luts`, `CompiledLayer`, `CompiledLayers`, `WeightPlanes`, and module documentation explaining per-stage blending and per-mask grain seeding.
- `crates/rollchrome-core/src/media/edit/masks.rs` — single `weights_at` + `local_from_weights` driving `local_at` and layer rendering; updated module and `MaskLayer` comments.
- `crates/rollchrome-core/src/media/edit/grain.rs` — require full-string hex before taking the 16-char prefix in `seed_from_source_sha256` so `"{source_sha256}:{mask_id}"` hashes via FNV-1a and does not collide with global grain.
- `crates/rollchrome-core/src/media/edit/mod.rs` — added `pub mod layers;` and re-exported `CompiledLayer`, `CompiledLayers`, `validate_mask_luts`, `apply_recipe_with_mask_luts`, and `MaskLuts` *(not listed explicitly in Change, added for consistent public API)*.
- `crates/rollchrome-core/src/media/edit/pipeline.rs` — `apply_recipe_with_mask_luts`, mask LUT validation, linear-colour/vignette/looks/display-colour/grain layer stages in export order, and `to_rgb8_with_layers`/`to_rgb16_with_layers`.
- `crates/rollchrome-core/src/media/edit/preview.rs` — `PreviewSession::render_with_mask_luts`, `render_rgba_frame_masked_with_base_and_layers`, per-layer bloom build (`build_combined_bloom_with_gains`), and fused layered Pass 1 / Pass 2 loop keeping unlayered renders on the unchanged path.
- `crates/rollchrome-core/src/tools/lut_library.rs` — `MaskLuts` and `resolve_mask_luts`.
- `crates/rollchrome-core/src/tools/mod.rs` — re-exported `MaskLuts` and `resolve_mask_luts` *(not listed explicitly in Change, mirrors `resolve_recipe_lut`)*.
- `crates/rollchrome-core/src/tools/edit.rs` — added `mask_luts: &MaskLuts` parameter to `render_and_write` and the four `export_edited_image*` functions, validating and forwarding to `apply_recipe_with_mask_luts`.
- `crates/rollchrome-core/src/tools/bulk_edit.rs`, `crates/rollchrome-core/src/tools/lut.rs` — passed `&MaskLuts::default()` to `render_and_write` (batches strip/carry no masks; required by signature change in design 6).
- `crates/rollchrome-core/src/automation/mod.rs` — resolved mask LUTs with `resolve_mask_luts` in `Automation::export` and passed `&mask_luts`.
- `crates/rollchrome-desktop/src/lib.rs`, `crates/rollchrome-desktop/src/commands/edit.rs` — resolved mask LUTs via `resolve_mask_luts` in `render_preview_impl` and `export_edited_image_with_options_impl` and forwarded through `AppState::render_preview`.
- `crates/rollchrome-core/tests/mask_layer_render_tests.rs` *(new)* — 13 acceptance tests (12 active + `#[ignore] benchmark_layered_masks`).
- `crates/rollchrome-desktop/tests/local_tools.rs` — added `a_mask_lut_is_resolved_for_the_preview_and_a_missing_one_names_the_mask`.
- Existing test files updated **only** by importing `MaskLuts` and adding `&MaskLuts::default()` to calls of `export_edited_image*` / `render_and_write` (56 call sites total; no assertions, names, or claims changed):
  - `crates/rollchrome-core/tests/automation_tests.rs` — 1 call (`export_edited_image_with_options`)
  - `crates/rollchrome-core/tests/bulk_edit_tests.rs` — 1 call (`export_edited_image`)
  - `crates/rollchrome-core/tests/export_tests.rs` — 30 calls (`export_edited_image`: 2, `export_edited_image_with_options`: 28)
  - `crates/rollchrome-core/tests/icc_tests.rs` — 1 call (`export_edited_image`)
  - `crates/rollchrome-core/tests/media_tests.rs` — 1 call (`render_and_write`)
  - `crates/rollchrome-core/tests/object_mask_tests.rs` — 4 calls (`export_edited_image`)
  - `crates/rollchrome-core/tests/tools_tests.rs` — 18 calls (`export_edited_image`: 17, `export_edited_image_with_resolver`: 1)
- `docs/rollchrome/mask-layers-plan.md` — status line updated to `ML-2 reported` and **As built (ML-2)** note added.
- `CLAUDE.md` — updated Rust test counts under **Gates**.
- `docs/briefs/ML-2.md` — filled in this **Report**.

### Deviations

1. **Branch name:** Committed on the worktree's existing branch `PabloGTUOC/ml-2` (cut from `main` at `e3d5e4a`), matching the workspace setup rather than creating a separate `ml-2` branch.
2. **Unchanged files listed as optional in Change:** `looks.rs` and `vignette.rs` already exposed all needed `pub` items (`build_combined_bloom`, `build_combined_bloom_with_gains`, `aces_narkowicz`, `CompiledVignette::gain_with_v`), so neither needed modification.
3. **`bulk_edit.rs` and `lut.rs`:** Both call `tools::edit::render_and_write`, whose signature gained `mask_luts: &MaskLuts` per design 6; each received `&MaskLuts::default()` with no behavioural change.
4. **Module re-exports:** Re-exported `MaskLuts` and `resolve_mask_luts` in `tools/mod.rs`, and `CompiledLayer`, `CompiledLayers`, `validate_mask_luts`, `apply_recipe_with_mask_luts`, `MaskLuts` in `media/edit/mod.rs`.

### Fail-proofs

1. **Test 1 (`a_pixel_no_mask_covers_takes_exactly_the_global_arithmetic`):** Temporarily forced `let w = 1.0f32;` in `CompiledLayer::apply_display_colour` (`crates/rollchrome-core/src/media/edit/layers.rs`) and ran the test:
   - Result: `FAILED. 0 passed; 1 failed` — `assertion left == right failed: export 8-bit (all_colour_tools): uncovered pixel (68,0) changed (left: [69, 30, 113], right: [24, 27, 80])`.
   - Reverted and re-ran: passed.
2. **Test 11 (`a_range_mask_does_not_move_with_its_own_layer`):** Temporarily read the composite (`px[0..3]` / `in_px[0..3]`) instead of `base_row` in `pipeline.rs` (`apply_adjustments_masked_with_layers`) and `preview.rs` (`render_rgba_frame_masked_with_base_and_layers`) and ran the test:
   - Result: `FAILED. 0 passed; 1 failed` — `assertion left == right failed: export 8-bit: luminance-range mask selection must read base, not composite` (base selection had 1,664 pixels; composite selection was empty `[]`).
   - Reverted and re-ran: passed.

### Benchmark (`benchmark_layered_masks`, release build)

Command: `cargo test --release -p rollchrome-core --test mask_layer_render_tests benchmark_layered_masks -- --ignored --nocapture`

Power state (`pmset -g batt`):
```
Now drawing from 'AC Power'
 -InternalBattery-0 (id=35651683)	10%; charging; 2:38 remaining present: true
```

| Masks | Drag p95 (ms) | Settle p95 (ms) |
|---:|---:|---:|
| 0 | 1.39 | 5.15 |
| 1 | 10.28 | 41.61 |
| 4 | 48.68 | 224.67 |
| 8 | 135.61 | 412.42 |

*(Earlier run on `Battery Power` at 6% early warning measured: 0 masks 1.29 / 6.84 ms; 1 mask 10.32 / 52.00 ms; 4 masks 49.73 / 182.24 ms; 8 masks 118.92 / 389.63 ms.)*

### Gate outputs

#### Rust gates (before → after)

| Gate | Before (`e3d5e4a`) | After (`PabloGTUOC/ml-2`) |
|---|---|---|
| `cargo fmt --all --check` | — | exit 0 (clean) |
| `cargo clippy --workspace --all-targets -- -D warnings` | — | exit 0 (clean) |
| `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings` | — | exit 0 (clean) |
| `cargo build --workspace` | — | exit 0 |
| `cargo test --no-fail-fast --workspace` | 1296 passed, 0 failed, 6 ignored | **1309 passed, 0 failed, 7 ignored** (exit 0) |
| `cargo test --no-fail-fast -p phototools-core` | 546 passed, 0 failed, 0 ignored | **546 passed, 0 failed, 0 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core` | 582 passed, 0 failed, 1 ignored | **594 passed, 0 failed, 2 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core --features apple-raw` | 593 passed, 0 failed, 1 ignored | **605 passed, 0 failed, 2 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core --features film` | 606 passed, 0 failed, 4 ignored | **618 passed, 0 failed, 5 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-core --features film,film-ql` | 620 passed, 0 failed, 4 ignored | **632 passed, 0 failed, 5 ignored** (exit 0) |
| `cargo test --no-fail-fast -p phototools-desktop` | 26 passed, 0 failed, 0 ignored | **26 passed, 0 failed, 0 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-desktop` | 32 passed, 0 failed, 0 ignored | **33 passed, 0 failed, 0 ignored** (exit 0) |
| `cargo test --no-fail-fast -p rollchrome-cli` | 8 passed, 0 failed, 0 ignored | **8 passed, 0 failed, 0 ignored** (exit 0) |

New core test target `crates/rollchrome-core/tests/mask_layer_render_tests.rs`: `12 passed; 0 failed; 1 ignored` (exact names: `a_pixel_no_mask_covers_takes_exactly_the_global_arithmetic`, `full_coverage_layer_equals_the_same_tool_applied_globally`, `a_mask_grain_acts_only_where_it_covers_and_matches_global_strength`, `half_opacity_blends_halfway_between_below_and_the_layer`, `masks_stack_in_list_order`, `a_layer_acts_on_top_of_the_global_settings`, `a_mask_lut_missing_from_the_library_is_refused_naming_the_mask`, `a_mask_lut_not_passed_or_with_the_wrong_hash_is_refused_naming_the_mask`, `export_matches_preview_with_eight_layered_masks`, `layered_masks_follow_a_crop_and_a_rotation`, `a_range_mask_does_not_move_with_its_own_layer`, `a_disabled_or_transparent_mask_layer_changes_nothing`, plus `#[ignore] benchmark_layered_masks`).

New desktop test in `crates/rollchrome-desktop/tests/local_tools.rs`: `a_mask_lut_is_resolved_for_the_preview_and_a_missing_one_names_the_mask` (`15 passed; 0 failed` in `local_tools`, `33 passed; 0 failed` in `rollchrome-desktop`).

ML-1 regression test `a_v3_recipe_renders_the_same_bytes_after_the_model_change` and `benchmark_edit_preview` passed unchanged in `cargo test`.

#### Frontend gates

- `npm --prefix frontend/rollchrome run typecheck` — exit 0 (`vue-tsc --build --force` clean)
- `npm --prefix frontend/rollchrome run build` — exit 0 (`135 modules transformed`, built in 840 ms)
- `npm --prefix frontend/rollchrome run check:edit` — exit 0 (`PASSED all checks`; Drag p95 = 10.1 ms ≤ 50 ms, Settle p95 = 41.7 ms ≤ 120 ms)
- `npm --prefix frontend/rollchrome run check:masks` — exit 0 (`15/15` assertions passed)
- `npm --prefix frontend/rollchrome run check:local-detail` — exit 0 (`8` assertions passed)
- `npm --prefix frontend/rollchrome run check:export` — exit 0 (`11 browser assertions, Failures: 0`)

### Unverified / Notes

- `benchmark_edit_preview` passed in every dev-profile `cargo test` run, and its unlayered path in `preview.rs` is unchanged (`layers.is_none()` bypasses the layered loop). When additionally invoked manually under `--release`, the host exhibited CPU/thermal contention while charging from 7–10% after wake (Drag min 8.93 ms / median 9.54 ms on first AC run, Settle median 35.0 ms / Drag p95 9.30 ms on earlier battery run, but p95 outlier spikes up to 20.57–23.53 ms on drag and 42.5–59.7 ms on settle tripped the `#[cfg(not(debug_assertions))]` p95 timing assertions). Recommend re-checking `cargo test --release -p rollchrome-core --test media_tests benchmark_edit_preview` on an idle, charged machine during review.
- Idea for later (G11 — not implemented here): caching per-mask `CompiledLayer` tables and bloom pyramids inside `PreviewSession` keyed by each mask's layer parameters would avoid rebuilding tables/blooms for untouched masks when dragging a global slider or another mask's slider.

---

## Review

*Written by the architect, after re-running the gates on the branch.*

**Approved** (2026-12-20), on `PabloGTUOC/ml-2` at `c650bd0`.

What was checked:

1. **Gates re-run on the branch, on mains power:** `fmt`, both `clippy` runs and `build` clean;
   workspace 1309 passed / 7 ignored; `phototools-core` 546; `rollchrome-core` 594 (2 ignored);
   `apple-raw` 605 (2); `film` 618 (5); `film,film-ql` 632 (5); `phototools-desktop` 26;
   `rollchrome-desktop` 33; `rollchrome-cli` 8 — every number the brief expected.
2. **Existing tests (G7).** The diff to the seven existing test files is only the `MaskLuts`
   import, `&MaskLuts::default()` at 56 call sites, and rustfmt re-wrapping those calls: no
   assertion, name or claim changed. The 13 new tests carry the briefed names; the one new
   `#[ignore]` is the benchmark the brief asked to be ignored.
3. **The design.** One weights function (`CompiledMasks::weights_at`) now feeds both `local_at`
   and the layers, so slider and layer coverage cannot drift; ML-1's byte-identity test still
   passes. `layers.rs` holds the per-group methods both pipelines call; identity layers compile
   nothing and take the old path. Mask LUTs are resolved in core (`resolve_mask_luts`) and only
   called from the desktop and automation (G1), and a missing or mismatched one is refused naming
   the mask in resolution, validation and compilation.
4. **One change outside the listed files, accepted:** `grain::seed_from_source_sha256` now takes
   the 16-hex-digit fast path only when the whole string is hex, so `"{sha}:{mask}"` hashes in full
   instead of colliding with the global seed. A real source SHA-256 is all hex and seeds exactly as
   before; the existing grain tests pass.
5. **The report's warning about `benchmark_edit_preview` in release.** Run in release on mains
   power on this M4 Pro, back to back: `main` failed it too (painted-mask settle p95 48.0 ms against
   45 ms) and the branch missed by 1 ms (settle p95 41.0 ms against 40 ms), with medians the same on
   both (settle 36.1 vs 36.7 ms, four masks 51.6 vs 52.3 ms). The budgets are tight for this machine
   in release whatever the branch; not a regression of ML-2. The gate (debug profile) passes.

Measured cost, accepted under D2 (no budget for layered masks): one full-frame mask with a curve,
HSL, grading, LUT and glow adds about 9 ms to a drag and 36 ms to a settle; eight such masks reach
136 ms / 412 ms. agy's idea of caching each mask's compiled tables and bloom in the session is the
obvious next speed-up if the owner finds eight heavy masks sluggish; it is not part of this step.
