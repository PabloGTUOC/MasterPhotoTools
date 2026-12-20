# `ML-2` · Rendering mask layers

> **Status:** briefed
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

- [ ] `rollchrome-core` gains exactly these tests, in `tests/mask_layer_render_tests.rs`. Unless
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
- [ ] `rollchrome-desktop` gains `a_mask_lut_is_resolved_for_the_preview_and_a_missing_one_names_the_mask`.
- [ ] Each test can fail for the reason its name gives. For test 1, temporarily make the layer
  blend use weight 1 everywhere; for test 11, temporarily read the composite instead of the base;
  confirm each fails, revert, and say so in the Report.
- [ ] The ML-1 test `a_v3_recipe_renders_the_same_bytes_after_the_model_change` and
  `benchmark_edit_preview` pass unchanged.
- [ ] Counts (measure the **before** yourself and report it): `rollchrome-core` 582 → 594 passing,
  ignored 1 → 2; `apple-raw` 593 → 605 (2 ignored); `film` 606 → 618 (5 ignored); `film,film-ql`
  620 → 632 (5 ignored); `rollchrome-desktop` 32 → 33; workspace 1296 → 1309 (7 ignored).
  `phototools-core` 546, `phototools-desktop` 26, `rollchrome-cli` 8 unchanged.
- [ ] The benchmark's table in the Report, run in release on mains power
  (`cargo test --release -p rollchrome-core --test mask_layer_render_tests benchmark_layered_masks -- --ignored --nocapture`).
  If the Mac is on battery (`pmset -g batt`), run it anyway and say so next to the table.
- [ ] No `todo!()`, bare lock `unwrap()` or swallowed error on a shipped path (G10); no logic in a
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

*Written by the implementer.*

---

## Review

*Written by the architect, after re-running the gates on the branch.*
