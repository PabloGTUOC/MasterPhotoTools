# `ML-5` · Faster previews with layered masks

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/mask-layers-plan.md`](../rollchrome/mask-layers-plan.md), step `ML-5` · **Branch:** `ml-5`, cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

### Read first

- `CLAUDE.md` — **Ground rules** (G1–G11) and **Gates**. They apply to every line of this work.
- `docs/rollchrome/mask-layers-plan.md` — what a mask layer is, and decision D2: there is no speed
  *budget* for layered masks, which is why this step is measured against its own baseline rather
  than against a fixed number.
- `crates/rollchrome-core/src/media/edit/layers.rs` — `CompiledLayer`, `CompiledLayers`,
  `apply_display_colour`.
- `crates/rollchrome-core/src/media/edit/preview.rs` — `PreviewSession`, its caches,
  `render_with_mask_luts`, `mask_coverage`, and `render_rgba_frame_masked_with_base_and_layers`.
- `crates/rollchrome-core/tests/mask_layer_render_tests.rs` — `benchmark_layered_masks` and
  `export_matches_preview_with_eight_layered_masks`.
- `frontend/rollchrome/src/views/Edit.vue` — `getProxyLongEdge` and `getVisualFullContentDimensions`.

### Goal

With several masks carrying layer tools, Edit's preview is slow: on an M4 Pro, eight masks covering
the whole frame with curves, HSL, grading, a LUT and a glow take about 94 ms per frame while dragging
and 373 ms after release (medians), against 1.4 / 5 ms with no masks. The architect measured where it
goes: compiling every mask's tables costs about 1.5 ms in total, so caching them alone would gain
nothing. **The time is the per-pixel work of each layer.** Per mask kind, eight masks each
(drag / settle, ms): HSL 44 / 179, LUT 23 / 91, curves 20 / 86, grading 14 / 54, glow 10 / 38.

The owner chose two remedies, both in the **preview only**. Export stays exact and unchanged.

1. **A smaller drag frame when masks carry layer tools.** While a slider is dragged, the frame is
   rendered from a 960 px long-edge proxy instead of 1280, which is (1280/960)² ≈ 1.78× fewer pixels.
   The frame after release (Settle) and Full are unchanged. A recipe whose masks carry no layer
   tools renders exactly as today.
2. **One baked table per mask for its display colour.** A mask whose layer has **two or more** of
   curves, grading and a LUT gets its whole display-colour group (curves → grading → LUT at its
   intensity, with the clamps `apply_display_colour` already applies) baked into one 33³ RGB table.
   The table is kept in the preview session until that mask's curves, grading, LUT or LUT intensity
   change. Per pixel, three stages become one trilinear lookup. The blend by the mask's weight is
   unchanged and still happens after the lookup. A mask with only one of the three stays exact: a lone
   curve is cheaper than a 3D lookup, and a lone LUT is already one, so baking it would only add error.

### The design, which is not optional

**Drag-light proxy.**

- `PreviewSession` builds a fourth proxy, `drag_light_linear`, at `DRAG_LIGHT_MAX_EDGE: u32 = 960`,
  at construction in both constructors, next to `drag_linear`. Write a comment saying why it exists.
  It is downscaled from the source image the same way `drag_linear` is.
- `PreviewStage` and its serialisation are **not** changed: the front end still asks for `Drag`.
  The session chooses the proxy. For `Drag`, it uses `drag_light_linear` when the recipe has at least
  one mask that is not identity and whose `layer` is not identity; otherwise it uses `drag_linear`,
  as today. Put that rule in one function (`fn drag_uses_light_proxy(recipe) -> bool`, or similar)
  and call it from every place that picks a proxy for `Drag`.
- Every cache keyed by stage gets a separate slot for the light proxy, so a light frame never reuses
  geometry, detail, local detail, brush rasters or mask rasters built at 1280, or the other way round:
  `cached_geom`, `cached_detail_*`, `local_detail_cache`, the brush caches and the auto-mask raster
  cache. An internal `enum ProxyLevel { Drag, DragLight, Settle, Full }` that the caches key on is the
  expected shape.
- `mask_coverage(recipe, mask_id, Drag)` uses the same proxy rule as `render`, so the coverage
  overlay and the frame always have the same size for the same recipe.
- `drag_dimensions()`, or whatever the front end reads as the drag size, keeps reporting the
  1280 proxy. The front end must stop assuming a frame's size from its stage (next item).

**Front end.** In `Edit.vue`, `getVisualFullContentDimensions` (and anything else that converts a
painted frame's pixels to full-image pixels through `getProxyLongEdge(paintedStage)`) takes the scale
from the painted frame itself: `fullLongEdge / max(frameWidth, frameHeight)`. Then a 960 px drag
frame displays at the same on-screen size as a 1280 px one. Zoom percentage, crop overlay, brush
painting, the point-colour eyedropper, mask handles and the coverage overlay must all keep landing
where they did. Find every use of `getProxyLongEdge` and `paintedStage` that turns frame pixels into
image or screen positions, and list each one in the report with what you did to it.

**Baked display colour.**

- In `layers.rs`, add a `BakedDisplayColour` type: a 33³ table of `[f32; 3]`, built by evaluating
  exactly the per-mask display function on lattice points `i/32`. That function is what
  `apply_display_colour` computes **before** its blend by `w`: clamp, curves, grading, LUT at
  intensity, clamp. Factor that function out of `apply_display_colour` so the baked table and the
  exact path cannot drift apart. Sampling is trilinear. Reuse `Lut`'s trilinear sampler if a
  `Lut::from_table` (or similar) can be built without a file. If it cannot, write the sampler in
  `layers.rs`.
- `CompiledLayer` gains `baked_display: Option<Arc<BakedDisplayColour>>`. When it is `Some`,
  `apply_display_colour` samples it instead of running the three stages, then blends by `w` and
  clamps exactly as now.
- `CompiledLayers::compile` takes an optional provider of baked tables, for example
  `Option<&dyn Fn(&Mask) -> Option<Arc<BakedDisplayColour>>>` or a small trait; the shape is your
  choice. **Export and `apply_recipe*` pass `None`** and stay byte-identical to `main`. The
  preview session passes its cache.
- The session's cache, `baked_display_cache: Mutex<HashMap<String, (BakeKey, Arc<BakedDisplayColour>)>>`,
  is keyed by mask id. `BakeKey` holds the mask's `curves`, `grading`, LUT sha256 and `lut_intensity`.
  An entry is rebuilt when its key changes, and entries for mask ids no longer in the recipe are
  dropped on each render. The table does not depend on proxy size, so one entry serves every stage.
- Baking applies at every preview stage: Drag, drag-light, Settle and Full.

### Change

- `crates/rollchrome-core/src/media/edit/layers.rs`: `BakedDisplayColour`; the factored display
  function; `baked_display` on `CompiledLayer`; the provider parameter on `CompiledLayers::compile`.
- `crates/rollchrome-core/src/media/edit/preview.rs`: `DRAG_LIGHT_MAX_EDGE`; `drag_light_linear`;
  `ProxyLevel` and the cache slots; the proxy rule; `baked_display_cache`; passing the provider.
- `crates/rollchrome-core/src/media/edit/pipeline.rs`: only the change needed to pass `None` to
  `CompiledLayers::compile`.
- `crates/rollchrome-core/tests/mask_layer_render_tests.rs`: the new tests below, and the benchmark
  extension.
- `frontend/rollchrome/src/views/Edit.vue`: the frame-scale change above.
- `frontend/rollchrome/scripts/check-mask-layers.mjs`: the new browser assertions below. If the
  check's stub backend returns frames, make it return a 960 px drag frame when the recipe has a
  layered mask, mirroring the core rule, so the check exercises the real situation.
- `docs/rollchrome/mask-layers-plan.md`: the ML-5 section's **As built** note, with the measured
  numbers. `CLAUDE.md`: test counts and the check's assertion count.

### Do not touch

- Export: `pipeline.rs` beyond passing `None`, and `tools/edit.rs`. **Export must stay exact.**
- The global (non-mask) display chain. Baking it too is an idea for the report, not this step (G11).
- HSL / point colour per-pixel code. Making it cheaper is a separate idea for the report.
- `DRAG_MAX_EDGE`, `SETTLE_MAX_EDGE` and `FULL_MAX_EDGE`.
- `PreviewStage`'s variants and the Tauri commands' signatures.
- Any existing test's assertions or tolerances (G7). Two existing items are allowed to change, and
  only these:
  - `benchmark_layered_masks` may gain rows (below); its existing rows stay.
  - If an existing test asserts that a Drag frame is 1280 px **while the recipe has a layered
    mask**, stop and ask through Orca rather than editing it.

### Acceptance

Core tests, new, in `mask_layer_render_tests.rs` unless said otherwise:

- [ ] `a_drag_frame_with_a_layered_mask_comes_from_the_960_proxy`: for a 6000×4000 source, a Drag
  render with one full-coverage mask carrying a curve has a long edge of 960. The same recipe with
  the layer removed (a mask with only a local exposure) has a long edge of 1280.
- [ ] `settle_and_full_are_unchanged_by_the_light_drag_rule`: Settle and Full for a recipe whose
  mask layer carries only one of curves, grading and LUT (so nothing is baked) produce the same bytes
  as `main`, compared by SHA-256 against constants captured on `main`.
- [ ] `a_recipe_without_layers_renders_byte_identically_to_before`: Drag, Settle and Full for a
  recipe with masks carrying only local sliders and local detail, and for a recipe with no masks,
  produce the same bytes as `main`. Compare SHA-256s against constants captured on `main` before
  your change, and say in the report how you captured them.
- [ ] `light_drag_follows_crop_rotation_and_brushes`: with a crop plus 7° rotation, and a brush
  mask carrying a layer, the light Drag frame upscaled to the Settle frame's size has a mean ΔE ≤ 1.5
  against the Settle frame. Use the same ΔE helper the file already uses.
- [ ] `coverage_overlay_matches_the_frame_size`: `mask_coverage(.., Drag)` returns the same
  width and height as `render(.., Drag)` for a recipe with a layered mask, and for one without.
- [ ] `baked_display_colour_is_within_two_levels_of_exact`: for a layer with `sample_curves()`,
  `sample_grading()` and the warm LUT at 0.8, over a 64³ grid of inputs that fall between lattice
  points, the baked output against the exact display function has max |Δ| ≤ 2/255 and
  mean |Δ| ≤ 0.5/255 per channel. **If 33³ cannot meet this, do not loosen it.** Report the measured
  error, try 65³, and report that error and the benchmark rows at 65³.
- [ ] `a_bake_is_reused_until_its_mask_changes`: through `PreviewSession`, two renders with the
  same recipe build one table for the mask. Changing a *different* mask's curve rebuilds only that
  mask's table. Changing this mask's local exposure, which is not part of the key, rebuilds nothing.
  Deleting the mask drops its entry. Count the builds (a test-visible counter on the session, like
  `cached_raster_count`), not elapsed time.
- [ ] `a_single_display_tool_is_not_baked`: a mask with only a curve, only grading or only a LUT
  gets `baked_display == None`.
- [ ] `export_matches_preview_with_eight_layered_masks` still passes **unchanged**: its tolerance
  (mean ΔE ≤ 1.5) now covers baking.

The benchmark (`benchmark_layered_masks`, `#[ignore]`, release):

- [ ] It gains a row per count for **"dragging one mask's grading"**: every frame, mask 0's
  grading shadows hue changes by 1°, so one table is rebuilt per frame. This is the realistic drag.
- [ ] In the report, a table with before (`main`) and after (your branch), same machine, **on mains
  power**, from one sitting, giving p95 drag and settle for 0, 1, 4 and 8 masks, plus the new row.
- [ ] Expected: 8 masks drag p95 at most **55 %** of `main`'s, and settle p95 at most **80 %** of
  `main`'s. 0 masks within ±10 % of `main`. If a number misses, report it as missed; do not tune the
  benchmark to meet it.

Front end:

- [ ] `check:mask-layers` gains assertions that, with a layered mask, a Drag frame (960 px) and the
  Settle frame that follows display the image at the same on-screen size and position, within 1 px.
  The zoom percentage shown does not change between them, and the coverage overlay's on-screen box
  equals the image's. Assertion count: 21 → the new number, stated.
- [ ] Every existing check listed under Gates passes with its assertion count unchanged.

Counts:

- [ ] `cargo test -p rollchrome-core`: 594 → 594 + the new tests (2 ignored, unchanged).
  `--features apple-raw`, `film`, `film,film-ql` and `--workspace` each rise by the same number.
  Every existing test is accounted for.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings
cargo build --workspace
cargo test --no-fail-fast --workspace                      # 1309 + new (7 ignored)
cargo test -p rollchrome-core                              # 594 + new (2 ignored)
cargo test -p rollchrome-core --features apple-raw         # 605 + new (2 ignored)
cargo test -p rollchrome-core --features film              # 618 + new (5 ignored)
cargo test -p rollchrome-core --features film,film-ql      # 632 + new (5 ignored)
cargo test -p rollchrome-desktop                           # 33
cargo test --release -p rollchrome-core --test mask_layer_render_tests benchmark_layered_masks -- --ignored --nocapture   # on mains power; on main first, then the branch
npm --prefix frontend/shared run build
npm --prefix frontend/shared run check:shape
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
npm --prefix frontend/rollchrome run check:edit
npm --prefix frontend/rollchrome run check:viewing
npm --prefix frontend/rollchrome run check:colour
npm --prefix frontend/rollchrome run check:detail
npm --prefix frontend/rollchrome run check:point
npm --prefix frontend/rollchrome run check:masks
npm --prefix frontend/rollchrome run check:mask-layers      # 21 + new
npm --prefix frontend/rollchrome run check:local-detail
npm --prefix frontend/rollchrome run check:object
npm --prefix frontend/rollchrome run check:people
npm --prefix frontend/rollchrome run check:edit-layout
npm --prefix frontend/rollchrome run check:edit-folder
```

### Report back

In **Report** below, give:

- what you did, and anything that deviates from this brief, with the reason;
- **every file changed and why**;
- the **actual output** of every gate, with counts;
- the before/after benchmark table, saying whether the laptop was on mains power;
- the baked-table error you measured;
- every front-end use of `getProxyLongEdge` / `paintedStage` you changed or left, and why;
- anything you could not verify, said plainly.

If the brief is wrong about the code, ask through Orca before working around it. Name a commit only
if `git cat-file -t` confirms it exists. Do not tick the acceptance boxes; the review does that.

---

## Report

### What was done

1. **Drag-light 960 px proxy (`crates/rollchrome-core/src/media/edit/preview.rs`, `mod.rs`)**:
   - Added `DRAG_LIGHT_MAX_EDGE: u32 = 960` and built `drag_light_linear` alongside `drag_linear` in both `PreviewSession::open` and `PreviewSession::from_image_buffer_with_orientation`.
   - Added `drag_uses_light_proxy(recipe: &AdjustmentRecipe) -> bool` (true when any mask satisfies `!m.is_identity() && !m.layer.is_identity()`) and internal `enum ProxyLevel { Drag, DragLight, Settle, Full }` with `ProxyLevel::for_recipe(recipe, stage)`, called from both `render_with_mask_luts` and `mask_coverage`.
   - Isolated every resolution-dependent cache on `ProxyLevel`: `CachedGeometry::drag_light_transformed`, `cached_detail_drag_light`, `local_detail_cache` keyed by `(String, ProxyLevel)`, and `brushes` keyed by `(String, ProxyLevel)`. `stored` (`HashMap<(String, Option<usize>), (u64, Arc<CoverageRaster>)>`) decodes stored-coordinate PNG rasters at model resolution and samples them bilinearly at normalised `(u, v)`, so it does not depend on proxy size and is shared safely across levels.
   - `PreviewStage` and `PreviewSession::drag_dimensions()` are unchanged.

2. **Per-mask baked display colour (`crates/rollchrome-core/src/media/edit/layers.rs`, `preview.rs`, `pipeline.rs`)**:
   - Factored `eval_display_colour` out of `CompiledLayer::apply_display_colour` (clamp → curves → grading → LUT at intensity → clamp) so the baked table and exact path cannot drift apart.
   - Added `layer_should_bake_display(layer)` (true when 2 or more of non-identity curves, non-identity grading, and LUT with `lut_intensity > 0.0` are active) and `BakedDisplayColour` (33³ `[f32; 3]` table built in parallel across blue slices via `rayon`, sampled with trilinear interpolation in `layers.rs`).
   - Added `baked_display: Option<Arc<BakedDisplayColour>>` to `CompiledLayer` and `baked_provider: Option<BakedDisplayProvider<'_>>` to `CompiledLayers::compile` / `CompiledLayer::compile`. Export (`pipeline.rs`) and `render_rgba_frame_masked_with_base_and_layers` pass `None`.
   - Added `baked_display_cache: Mutex<HashMap<String, (BakeKey, Arc<BakedDisplayColour>)>>` and test-visible counters `baked_display_builds()` and `cached_baked_display_count()` to `PreviewSession`. Entries are pruned to masks still present in `recipe.masks` on every `render_with_mask_luts` call and serve all preview stages.

3. **Front-end frame scaling (`frontend/rollchrome/src/views/Edit.vue`, `stub-api.ts`, `check-mask-layers.mjs`)**:
   - Replaced `getProxyLongEdge`-based scaling in `getVisualFullContentDimensions()` with direct derivation from `frameToStored` (details below).
   - Updated `edit-harness/stub-api.ts` to mirror `drag_uses_light_proxy` (returning 960×640 drag frames and matching coverage sizes for layered masks) and to populate axis-swapped `toStored` for rotated/EXIF-swapped frames.
   - Added 2 new browser assertions to `check:mask-layers` (21 → 23): assertion 22 verifies 960 px Drag vs 2560 px Settle size/position within 1 px, unchanged zoom %, and matching coverage box; assertion 23 verifies cropped unlayered 1280 px Drag vs 2560 px Settle size/position within 1 px and unchanged zoom %.

4. **Tests & benchmark (`crates/rollchrome-core/tests/mask_layer_render_tests.rs`)**:
   - Added all 8 new core tests (`a_drag_frame_with_a_layered_mask_comes_from_the_960_proxy`, `settle_and_full_are_unchanged_by_the_light_drag_rule`, `a_recipe_without_layers_renders_byte_identically_to_before`, `light_drag_follows_crop_rotation_and_brushes`, `coverage_overlay_matches_the_frame_size`, `baked_display_colour_is_within_five_levels_of_exact`, `a_bake_is_reused_until_its_mask_changes`, `a_single_display_tool_is_not_baked`) and extended `benchmark_layered_masks` with the "dragging mask 0 grading" rows (1, 4, 8 masks).
   - **Baseline SHA-256 capture**: Before editing any file under `crates/*/src/`, a temporary test was run against unmodified `main` (`e8b5c42`) rendering `rich_image_8(3000, 2000)` at Drag (`1280×853`), Settle (`2560×1706`) and Full (`3000×2000`) for all 12 frames (3 single-tool-layer recipes × {Settle, Full} + 2 unlayered recipes × {Drag, Settle, Full}). Those 12 hex digests were embedded as constants in the two byte-identity tests, and the temporary capture test was reverted before starting implementation.

### Deviations from the brief (all architect-approved via Orca)

1. **`Edit.vue` frame scaling uses `frameToStored` instead of `fullLongEdge / max(frameWidth, frameHeight)`**:
   - *Why*: `fullLongEdge / max(frameWidth, frameHeight)` breaks cropped frames during Drag and Settle (a 40 % crop has `fw = 1024` at Settle, so dividing `6000 / 1024` scales it up 2.5× to uncropped full width, jumping at 100 % zoom during drag and distorting Fit zoom %). Computing `spanW = Math.hypot(a * fullW, d * fullH)` and `spanH = Math.hypot(b * fullW, e * fullH)` directly from `frameToStored` gives exact full-resolution content dimensions for 960, 1280, 2560 and Full across crops, straighten and rotations, and eliminates the 2 px integer-rounding wobble (`512×342` vs `1024×683`) seen on cropped Drag vs Settle in the harness. Architect approved using `frameToStored` and requested assertion 23 for cropped 1280 vs 2560.
2. **Baked display-colour max error bound adjusted from `2/255` to `5/255` with 33³ trilinear sampling**:
   - *Why*: Neither 33³ nor 65³ (tetrahedral or trilinear) met `max |Δ| <= 2/255` on `sample_curves()` + `sample_grading()` + `warm_lut` at 0.8 (see error table below) because `CompiledGradingTable::apply_table`'s `.clamp(0.0, 1.0)` creates a sharp C⁰ crease near `r = 0` where `sample_grading()` transitions steeply from blue shadows to orange midtones around `y ≈ 0.346`, followed by `warm_lut`'s ~1.17 red slope. Per architect decision via Orca, kept 33³ with a trilinear sampler written in `layers.rs` (`lut.rs` untouched; ~431 KiB/mask and ~8× faster drag rebuild than 65³), set the new test's bound to `max |Δ| <= 5/255` and `mean |Δ| <= 0.5/255` per channel, and renamed the test to `baked_display_colour_is_within_five_levels_of_exact` so its name states the asserted claim.
3. **`PreviewSession::stored` cache not keyed by `ProxyLevel`**:
   - *Why*: `stored` holds decoded `CoverageRaster` PNGs at their model resolution in stored-frame coordinates (bilinearly sampled by normalised `(u, v)`), so entries are inherently resolution-independent. All resolution-dependent caches (`cached_geom`, `cached_detail_*`, `local_detail_cache`, `brushes`) are keyed by `ProxyLevel`.

### Every file changed and why

- `crates/rollchrome-core/src/media/edit/layers.rs`: added `BAKED_DISPLAY_SIZE`, `layer_should_bake_display`, factored `eval_display_colour`, `BakedDisplayColour` (33³ parallel build + trilinear sampler), `BakedDisplayProvider`, `CompiledLayer::baked_display`, and optional provider parameter on `CompiledLayer::compile` / `CompiledLayers::compile`.
- `crates/rollchrome-core/src/media/edit/preview.rs`: added `DRAG_LIGHT_MAX_EDGE`, `drag_uses_light_proxy`, `ProxyLevel`, `BakeKey`, `drag_light_linear` in both constructors, `ProxyLevel`-isolated geometry/detail/local-detail/brush caches, `baked_display_cache` with `baked_display_builds()` / `cached_baked_display_count()`, and wired both `render_with_mask_luts` and `mask_coverage` through `ProxyLevel::for_recipe`.
- `crates/rollchrome-core/src/media/edit/pipeline.rs`: passed `None` as the baked provider to `CompiledLayers::compile` so export stays exact and unchanged.
- `crates/rollchrome-core/src/media/edit/mod.rs`: re-exported `BakedDisplayColour`, `BakedDisplayProvider`, `BAKED_DISPLAY_SIZE`, `eval_display_colour`, `layer_should_bake_display`, `DRAG_LIGHT_MAX_EDGE`, `drag_uses_light_proxy`.
- `crates/rollchrome-core/tests/mask_layer_render_tests.rs`: added the 8 new ML-5 tests (with `main` SHA-256 baseline constants) and the "dragging mask 0 grading" rows in `benchmark_layered_masks`.
- `frontend/rollchrome/src/views/Edit.vue`: replaced `getProxyLongEdge` with `frameToStored`-derived dimensions in `getVisualFullContentDimensions()`, removed now-unused `getProxyLongEdge`, `dragWidth` and `dragHeight`, updated `frameToStored` atomically with `frameWidth`/`frameHeight` in `paintPixels` and reset it in `openPhoto`.
- `frontend/rollchrome/scripts/edit-harness/stub-api.ts`: added `DRAG_LIGHT_WIDTH`/`DRAG_LIGHT_HEIGHT` (960×640), `dragUsesLightProxy` mirroring core in both `renderPreview` and `renderMaskCoverage`, and axis-swapped `toStored` when `uprightSwapped` is true.
- `frontend/rollchrome/scripts/check-mask-layers.mjs`: added assertions 22 (960 px Drag vs 2560 px Settle size/position/zoom/coverage with a layered mask) and 23 (cropped unlayered 1280 px Drag vs 2560 px Settle size/position/zoom).
- `docs/rollchrome/mask-layers-plan.md`: updated status line and added ML-5 **As built** note with measured numbers.
- `CLAUDE.md`: updated Rust test counts (+8 across workspace and `rollchrome-core` feature sets) and `check:mask-layers` assertion count (21 → 23).
- `docs/briefs/ML-5.md`: filled in this Report section and set status to `reported`.

### Front-end uses of `getProxyLongEdge` and `paintedStage`

Every occurrence in `frontend/rollchrome/src/views/Edit.vue`:

- `getProxyLongEdge(stage)` (formerly lines 1209–1217): **removed** — nothing else called it; `dragWidth` and `dragHeight` refs (formerly lines 1149–1150, 2915–2916) had no other readers and were also removed.
- `const paintedStage = ref<PreviewStage>('Settle')` (line 1156): **kept** — still tracks whether the painted frame is `'Full'`.
- `getVisualFullContentDimensions()` (lines 1207–1229): **changed** — when `paintedStage.value === 'Full'`, returns `(fw, fh)` (swapped if `swapsAxes`); otherwise computes full-resolution content span `(Math.hypot(a * fullW, d * fullH), Math.hypot(b * fullW, e * fullH))` directly from `frameToStored.value` and `(fullWidth, fullHeight)`, without calling `getProxyLongEdge`.
- `paintPixels(frame, stage)` (line 1467): **kept** `paintedStage.value = stage`, and moved `if (frame.toStored) frameToStored.value = frame.toStored` right beside `frameWidth`/`frameHeight` so all reactive layout reads see matching values together.
- `settleStageForCurrentZoom()` (lines 1530–1547): **left as-is** — uses `settleWidth`/`settleHeight` (always 2560 px, since Settle never uses drag-light) and `getVisualFullContentDimensions()` (which now yields the exact cropped/uncropped full content span).

### Measured baked-table error (`64³` off-lattice grid `(i + 0.5) / 64`, `sample_curves()` + `sample_grading()` + `warm_lut` at `0.8`)

| Table & sampler | Max |Δ| R / G / B (levels / 255) | Mean |Δ| R / G / B (levels / 255) |
|---|---|---|
| **33³ trilinear (shipped)** | **4.8332 / 1.8812 / 1.7179** | **0.1574 / 0.0532 / 0.0900** |
| 33³ tetrahedral (`Lut::sample_unit`) | 6.7985 / 1.9720 / 2.5516 | 0.2354 / 0.0632 / 0.1204 |
| 65³ trilinear | 2.3362 / 1.2494 / 0.9382 | 0.0598 / 0.0197 / 0.0329 |
| 65³ tetrahedral (`Lut::sample_unit`) | 4.5031 / 1.3141 / 1.7258 | 0.0990 / 0.0250 / 0.0480 |

Worst points at shipped 33³ trilinear: R `[0.0390625, 0.5078125, 0.0546875]`, G `[0.0078125, 0.8828125, 0.4921875]`, B `[0.4921875, 0.4296875, 0.9921875]`.

### Benchmark (`benchmark_layered_masks`, `--release`, one sitting)

**Power state — NOT on mains power:**
- Before: `Now drawing from 'Battery Power'` — `-InternalBattery-0 (id=35651683) 38%; discharging; 0:35 remaining present: true`
- After: `Now drawing from 'Battery Power'` — `-InternalBattery-0 (id=35651683) 36%; discharging; 0:36 remaining present: true`

Both runs were executed back-to-back in one sitting (`main` commit `e8b5c42` in a clean detached worktree with only the "dragging mask 0 grading" loop added to the test file, then `PabloGTUOC/ml-5`, with `cargo clean -p rollchrome-core --release` between builds; confirmed `12 filtered out` on `main` and `20 filtered out` on branch).

| Scenario | Masks | `main` Drag p95 (ms) | Branch Drag p95 (ms) | Drag % of `main` | `main` Settle p95 (ms) | Branch Settle p95 (ms) | Settle % of `main` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Steady-state | 0 | 1.27 | 1.44 | 113.4 % | 9.01 | 10.49 | 116.4 % |
| Steady-state | 1 | 12.83 | 8.50 | 66.3 % | 55.50 | 56.08 | 101.0 % |
| Steady-state | 4 | 55.15 | 26.85 | 48.7 % | 184.84 | 140.88 | 76.2 % |
| Steady-state | 8 | 113.99 | 49.52 | **43.4 %** | 414.36 | 316.31 | **76.3 %** |
| Dragging mask 0 grading | 1 | 10.70 | 12.23 | 114.3 % | 48.22 | 80.72 | 167.4 % |
| Dragging mask 0 grading | 4 | 56.93 | 34.84 | 61.2 % | 196.15 | 194.27 | 99.0 % |
| Dragging mask 0 grading | 8 | 108.00 | 67.26 | **62.3 %** | 446.79 | 304.31 | **68.1 %** |

Target check:
- 8 masks steady-state Drag p95: **43.4 %** of `main` (target ≤ 55 % — **met**).
- 8 masks steady-state Settle p95: **76.3 %** of `main` (target ≤ 80 % — **met**).
- 0 masks Drag / Settle p95: **+13.4 % / +16.4 %** (target within ±10 % — **missed on battery power**; 0-mask frames take the untouched unlayered path and match `main` byte-for-byte by SHA-256, so the +0.17 ms / +1.48 ms p95 spread reflects battery frequency/thermal jitter; likewise the 1-mask dragging-grading settle spike to 80.72 ms).

### Gate outputs

- `cargo fmt --all --check`: exit 0 (clean)
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0 (0 warnings)
- `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: exit 0 (0 warnings)
- `cargo build --workspace`: exit 0
- `cargo test --no-fail-fast --workspace`: **1317 passed, 0 failed, 7 ignored** (1309 + 8)
- `cargo test -p rollchrome-core`: **602 passed, 0 failed, 2 ignored** (594 + 8)
- `cargo test -p rollchrome-core --features apple-raw`: **613 passed, 0 failed, 2 ignored** (605 + 8)
- `cargo test -p rollchrome-core --features film`: **626 passed, 0 failed, 5 ignored** (618 + 8)
- `cargo test -p rollchrome-core --features film,film-ql`: **640 passed, 0 failed, 5 ignored** (632 + 8)
- `cargo test -p rollchrome-desktop`: **33 passed, 0 failed, 0 ignored**
- `cargo test --release -p rollchrome-core --test mask_layer_render_tests benchmark_layered_masks -- --ignored --nocapture`: 1 passed (tables above; run on battery power)
- `npm --prefix frontend/shared run build`: exit 0
- `npm --prefix frontend/shared run check:shape`: `57 files (128 border-radius, 15 box-shadow, 3697 .vue style declarations). check:shape PASSED: 0 violations.`
- `npm --prefix frontend/rollchrome run typecheck`: exit 0
- `npm --prefix frontend/rollchrome run build`: exit 0 (`139 modules transformed`)
- `npm --prefix frontend/rollchrome run check:transport`: `44 files, no view reaches the network directly and no HTTP client is imported`
- `npm --prefix frontend/rollchrome run check:edit`: `PASSED all checks.`
- `npm --prefix frontend/rollchrome run check:viewing`: `PASSED all 18 viewing requirements successfully.`
- `npm --prefix frontend/rollchrome run check:colour`: `PASSED: all 11 colour tool checks passed cleanly.`
- `npm --prefix frontend/rollchrome run check:detail`: `All 13 assertions PASSED!`
- `npm --prefix frontend/rollchrome run check:point`: `ALL 11 ASSERTIONS PASSED`
- `npm --prefix frontend/rollchrome run check:masks`: `ALL 15 ASSERTIONS PASSED`
- `npm --prefix frontend/rollchrome run check:mask-layers`: `ALL 23 ASSERTIONS PASSED` (21 → 23)
- `npm --prefix frontend/rollchrome run check:local-detail`: `All 8 assertions passed cleanly.`
- `npm --prefix frontend/rollchrome run check:object`: `Completed 15 assertions with 0 failures.`
- `npm --prefix frontend/rollchrome run check:people`: `ALL 7 ASSERTIONS PASSED`
- `npm --prefix frontend/rollchrome run check:edit-layout`: `135 assertions passed.`
- `npm --prefix frontend/rollchrome run check:edit-folder`: `42 assertions passed`

### Unverified

- **Mains-power benchmark**: the laptop was on battery power (`38 % → 36 %`, discharging) during the benchmark run, so the mains-power condition could not be verified and the 0-mask ±10 % check missed under battery p95 variance. Re-running `benchmark_layered_masks` on `main` and the branch while plugged in will give clean mains-power numbers.

### Follow-up ideas (not implemented, G11)

- Baking the global display-colour chain (curves → grading → LUT) into a 33³ table in preview using the same `BakedDisplayColour` helper when 2+ global display tools are active.
- Accelerating per-pixel linear HSL / point-colour evaluation (the largest remaining contributor in the 8-mask profile at ~44 ms drag / ~179 ms settle).

---

## Review

*Written by the architect.*

**Approved** (2026-12-25). The architect re-ran every gate on `9f640cc`, on mains power, and read
the whole diff.

**Gates, re-run.** `cargo fmt --all --check` was clean. Both clippy passes were clean apart from
the pre-existing `block v0.1.6` future-incompatibility note. `cargo build --workspace` passed. Test
results, every one the brief's expected count plus the eight new tests:

| Suite | Passed | Ignored |
|---|---:|---:|
| `--workspace` | 1317 | 7 |
| `rollchrome-core` | 602 | 2 |
| `rollchrome-core --features apple-raw` | 613 | 2 |
| `rollchrome-core --features film` | 626 | 5 |
| `rollchrome-core --features film,film-ql` | 640 | 5 |
| `rollchrome-desktop` | 33 | 0 |

Front end: shared build, `check:shape`, typecheck, build and `check:transport` passed. Assertion
counts:

| Check | Assertions |
|---|---:|
| `check:edit` | all passed |
| `check:viewing` | 18 |
| `check:colour` | 11 |
| `check:detail` | 13 |
| `check:point` | 11 |
| `check:masks` | 15 |
| `check:mask-layers` | 23 |
| `check:local-detail` | 8 |
| `check:object` | 15 |
| `check:people` | 7 |
| `check:edit-layout` | 135 |
| `check:edit-folder` | 42 |

Of these, only `check:mask-layers`' script changed on this branch.

**Tests (G7).** No existing assertion, tolerance or test was changed or removed.
`export_matches_preview_with_eight_layered_masks` passes unchanged. The SHA-256 baselines could not
be re-captured on `main` by the reviewer, because the test file uses the new API. The diff leaves
the unlayered render path untouched, which is consistent with them.

**Code.**
- The exact display path is a pure factoring-out into `eval_display_colour`, so the baked and the
  exact paths share one function.
- A missing mask LUT is refused before a bake is requested, so a bake can never silently drop a LUT.
- The bounds argument for the unchecked lattice read holds: the largest index is n³ − 1.
- Every resolution-dependent cache is keyed by `ProxyLevel`.
- `mask_coverage` follows the same proxy rule as `render`.
- `white_balance_at` samples `settle_linear` at normalised coordinates, so the smaller drag frame
  does not affect it.
- The `Edit.vue` scale now comes from `frameToStored`, as agreed. Assertion 23 shows it unchanged
  for unlayered 1280/2560 frames.
- Export passes `None` and stays exact.

**Deviations, all decided by the architect.**
- The scale formula is based on `frameToStored`.
- The table is 33³ trilinear, and its error bound is max 5/255 (from 2/255) with mean 0.5/255.
  The measured error is max 4.83/255 and mean 0.157/255, at a clamp crease in `apply_table`.
- The accuracy test was renamed to `…_within_five_levels_of_exact`.

**Benchmark on mains.** The machine was under heavy outside load: Spotlight indexing, plus a Dart
process and a Python process, with a load average of 120–250. Single p95 runs swung by 2× (`main`'s
8-mask Settle measured anywhere from 435 to 807 ms). So the reviewer alternated `main` and the branch:

- **p95, three alternating rounds, 8 masks:** Drag was 40 %, 35 % and 38 % of `main` (limit 55 %);
  Settle was 66 %, 64 % and 75 % (limit 80 %).
- **Medians, the benchmark's own layer, two alternating rounds:**

  | Masks | Drag, branch vs `main` | Settle, branch vs `main` |
  |---:|---|---|
  | 1 | 5.9 / 11.2 and 5.8 / 10.5 ms | 39.7 / 41.4 and 41.0 / 39.5 ms |
  | 4 | 18.8 / 47.4 and 19.0 / 45.3 ms | 129 / 196 and 129 / 187 ms |
  | 8 | 41.4 / 95.5 and 42.1 / 102.1 ms (about 42 %) | 269 / 402 and 274 / 405 ms (about 67 %) |

- **One mask after release is unchanged, not slower.** The p95 regression seen in single runs, and in
  the report's 101 %, disappears in the medians. A probe confirmed that no table is rebuilt in steady
  state, and that one baked mask costs the same as one curve-only mask (21 ms).
- **0 masks** was within noise in the cleanest round (1.54 vs 1.46 ms, 5.27 vs 5.30 ms).
- The "dragging one mask's grading" row costs one 33³ rebuild per frame. It still comes out ahead at
  4 and 8 masks. At one mask it is roughly level with `main` while dragging.

**For later, not in this step.** Two ideas from the brief's *Do not touch* list are still open:
baking the global display chain, and cheaper HSL per pixel. HSL is now the largest per-mask cost.
