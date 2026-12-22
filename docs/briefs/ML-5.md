# `ML-5` · Faster previews with layered masks

> **Status:** briefed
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

*Written by the implementer.*

---

## Review

*Written by the architect.*
