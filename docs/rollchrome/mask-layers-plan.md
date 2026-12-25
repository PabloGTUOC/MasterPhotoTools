# Mask layers — a mask takes every tool, not a sub-menu of its own

> **Status: decided 2026-12-19 (owner: D1–D5 below). [ML-1](../briefs/ML-1.md) done 2026-12-20; [ML-2](../briefs/ML-2.md) done 2026-12-20; [ML-3](../briefs/ML-3.md) done 2026-12-20; ML-4 done 2026-12-20; [ML-5](../briefs/ML-5.md), faster previews, done 2026-12-25. MV-48 awaits the Mac Studio.**
> Asked for by the owner after using Edit's masks: *"create a mask and then apply everything —
> light, LUTs, hues, colour grading, all options — to the mask, not that sub-menu of options
> within the mask area."* Supersedes decision 3 of the edit plan's Round 3
> ([`edit-plan.md`](edit-plan.md), "Local adjustments blend parameters, not images").

## Why a mask can do so little today

It was decided that way in Round 3 (ED-19, 2026-10-02), for speed, and every step since kept to it.

1. **The adjustment model.** A mask carries `LocalAdjustments`
   (`crates/rollchrome-core/src/media/edit/masks.rs`): ten numbers — exposure, contrast,
   highlights, shadows, whites, blacks, temperature, tint, saturation, vibrance — and, since RP-11b,
   `LocalDetail`: clarity, texture, dehaze, sharpness. Nothing else exists to set.
2. **The rendering model.** Each pixel's parameters are *global + Σ (coverage × mask value)*, added
   into the single per-pixel pass (`LinearBuffer::apply_adjustments_masked_with_base` in
   `pipeline.rs`). That works only for stages that are **a formula of a few numbers**. Tone curves,
   HSL, point colour, black & white, colour grading and the LUT are each compiled into a **table**
   once per frame (`ToneCurvesTable`, `CompiledHslTable`, `CompiledGradingTable`, the `Lut`), and
   two tables cannot be "added" by a weight. The module comment says it outright: *"Curves, HSL,
   grading, LUTs, effects and looks stay global."*
3. **The speed budget** (owner, option a): each mask may add at most 1.5 ms to a drag frame and
   5 ms to a settle frame. A mask evaluating its own tables cannot meet that on every pixel.
4. **The screen** follows the model. Selecting a mask hides the global Basic section
   (`v-show="!selectedMask"`) and shows a separate "Editing mask …" block in the Masks tab
   (`Edit.vue`, `data-testid="mask-editing"`) with only those fourteen sliders. The Light, Colour
   and Detail tabs have no idea a mask is selected.

So the limit is not an oversight in the screen: the screen shows exactly what the engine can do.
Giving masks every tool is an engine change first and a screen change second.

## What a person will be able to do

**There are no tools inside a mask.** A mask is only a selection; the tools are the normal ones.
(Owner, 2026-12-19: *"I don't want tools inside the mask, I want to be able to select the mask and
then apply the normal tools."*) The engine stores, per mask, the values the normal tools set while
that mask was selected — that is an implementation detail and never appears as a panel of its own.

Select a mask — in the list, or by clicking its pin on the photograph — and the **whole
adjustment panel edits that mask**: the Light, Colour and Detail tabs show the same sections, the
same sliders, the same curve, wheels, HSL bands and LUT picker, and every change applies only
where the mask covers. A bar above the tabs always says what is being edited (**Global** or the
mask's name, with its colour) and switches back with one click or `Esc`. The Masks tab keeps what
is about the **shape**: the list, the add buttons, components (add/subtract/intersect), brush,
invert, opacity, overlay, rename, delete. The "Editing mask" slider block goes away.

## Decisions that shape every step

1. **A mask is a layer.** Its adjustments act on the photograph *as the global adjustments left
   it*, and the result is blended in by the mask's coverage × opacity:
   `out = lerp(below, stage_mask(below), w)`. Masks stack in list order, each over the one before —
   the model Capture One uses, and the only one that gives a LUT or a curve a meaning inside a mask
   (a LUT "added" to a LUT means nothing).
2. **Today's sliders keep their arithmetic.** The fourteen existing local values (and `brightness`,
   which is a per-pixel formula and joins them) stay in the additive single pass, so **every v3
   sidecar renders bit-identically** after this work. Only the newly local stages use the layer
   blend. This also keeps a slider-only mask on today's budget.
3. **What becomes local:** brightness, hue, tone curve, HSL, point colour, black & white, colour
   grading, LUT and its intensity, and looks (glow, halation). Presence (clarity, texture, dehaze)
   already is.
4. **Everything goes into the mask but the crop** (D5). Vignette, grain, noise reduction and
   the sharpening settings are local as well. What stays global, shown disabled with "Global
   only" when a mask is selected: crop/rotate/straighten/flip (a mask is positioned in the frame
   they define), and the things that are not tools on pixels — Auto Tone, presets, copy/paste,
   history, snapshots, versions. Noise reduction and sharpening reuse RP-11b's frame per mask:
   amounts add to the global ones, radius and masking replace them inside the mask.
5. **Looks are local too** (D3). Glow and halation read their neighbourhood, so a mask with a look
   renders its own look frame from the image below it and blends it by coverage — the same shape
   RP-11b uses for local detail. The cost is a frame per such mask, accepted under D2.
6. **Coverage is computed once per frame.** The linear pass already evaluates every mask's weight
   per pixel; it writes them to a per-mask weight plane (u16, ≤ 8 planes) that the display pass
   reads, instead of evaluating the shapes twice. A pixel with weight 0 skips the mask's stages
   entirely and takes exactly the global arithmetic (tested).
7. **Masks still belong to their photograph.** Presets and Batch Grade never carry masks
   (edit-plan Round 3, decision 1), so a LUT chosen inside a mask is never batch-applied.
8. **The recipe becomes version 4.** New mask fields default to absent; a v3 sidecar loads and
   renders unchanged; a v4 sidecar is refused by an older build rather than opened with its mask
   looks silently dropped (`load_recipe` already refuses a newer version).
9. **Previews and exports agree** within ΔE ≤ 1.5 with layered masks (the ED-16 test pattern).

## The speed budget — none for layered masks (owner, D2)

The owner chose full function over a budget: a mask using table stages or a look may cost what it
costs. **The existing assertions stay exactly as they are** (G7): no masks ≤ 12 ms drag / 40 ms
settle, four slider-only masks ≤ 18 ms / 60 ms, because decision 2 keeps that path unchanged.
Layered masks are **measured and reported, not asserted**: ML-2's report gives p95 drag and settle
for one, four and eight full-frame masks each carrying a curve, HSL, grading, a LUT and a glow, so
a later regression can be seen. Up to **eight masks** (D4).

## Steps

Each step is one brief in `docs/briefs/`, implemented by agy on its own branch.

### `ML-1` · The mask layer in the model (core)
- `Mask` gains `layer: MaskLayer` — `curves`, `hsl`, `hue`, `black_and_white`, `point_colours`,
  `grading`, `lut`, `lut_intensity`, `looks`, `vignette`, `grain` — stored, rendered from ML-2.
  `LocalAdjustments` gains `brightness` and `LocalDetail` gains noise reduction and the sharpening
  settings; those three render in this step through the paths that exist. `Mask::is_identity`
  covers them. The front end carries a layer through a save untouched.
- Recipe version 4; `AdjustmentRecipe::default()` writes 4.
- Thirteen tests; the brief names them.

### `ML-2` · Rendering layers (core)
- Weight planes written by the linear pass (decision 5).
- Linear pass: after the global HSL / point colour / B&W, each mask with any of them applies its
  own compiled table to the result and blends by weight, in list order.
- After the global vignette and looks, each mask's vignette and look (a look frame from the image
  below it) blend by weight.
- Display pass (`to_rgb8/16_with_lut_curves_grading_and_grain`): after global curves → grading →
  LUT, each mask applies its own curves → grading → LUT and blends; then global grain, then each
  mask's grain blended by weight.
- `validate_lut` validates every mask's LUT as it does the global one; the preview and export load
  each mask's LUT, and a missing one is an error that names the mask
  (`a_mask_lut_that_is_missing_is_reported_with_the_mask_name`).
- `PreviewSession` caches each mask's compiled tables and loaded LUT, keyed by the mask's
  parameters, so dragging a global slider recompiles nothing of the masks'.
- Tests: `a_pixel_no_mask_covers_takes_exactly_the_global_arithmetic`;
  `a_mask_curve_changes_only_where_the_mask_covers`; `a_mask_lut_at_full_coverage_equals_the_lut_applied_globally`;
  `half_coverage_blends_halfway_between_below_and_the_layer`;
  `masks_stack_in_list_order`; `a_mask_glow_blooms_only_inside_its_coverage`;
  `export_matches_preview_with_layered_masks_within_delta_e_1_5`; `benchmark_edit_preview`
  unchanged, plus a reported (not asserted) run with one, four and eight layered masks.
- Looks per mask: a look frame rendered from the image below the mask and blended by weight,
  following `blend_local_detail`.
- **As built (ML-2):** Shared `CompiledLayer` / `CompiledLayers` live in `media/edit/layers.rs`,
  built once per render borrowing parsed LUTs from `MaskLuts` (no separate per-session table cache
  was added). Export records interleaved `u16` `WeightPlanes` once during the linear pass (reading
  `base` for range masks) when post-linear layer stages are active; preview computes weights once
  per pixel in Pass 1 via `CompiledMasks::weights_at` and keeps them in a 64-pixel stack chunk
  buffer for Pass 2 (zero heap allocation per pixel for ≤ 8 masks). Masks with identity layers take
  the existing unlayered path unchanged. `seed_from_source_sha256` hashes composite
  `"{source_sha256}:{mask_id}"` seeds with FNV-1a rather than truncating to the first 16 hex chars,
  keeping global grain seeds unchanged.

### `ML-3` · Edit target in the panel (front end)
- `EditContext` gains `editTarget` (`'global'` or a mask id) and one routed accessor pair —
  `targetValues` (the global recipe or the selected mask's fields, same shape) and
  `setTarget(path, value, commit)` — so every section reads and writes through it instead of
  `recipe` directly. Writing is in one place; the sections lose their mask special cases.
- A target bar above the tool tabs: "Editing: Global" or the mask's name and colour swatch, a
  Global button, `Esc` to return. The panel's border takes the mask's accent while a mask is
  targeted, so a change is never made to the wrong layer by mistake.
- Light, Colour, Detail tabs: all sections stay visible for a mask; global-only controls
  (decision 4) render disabled with "Global only". Section reset resets the target's section.
- The Masks tab loses the "Editing mask" slider block; the list, add buttons and shape tools stay.
  `MASK_LIMIT` becomes 8.
  Selecting a mask in the list or on the canvas sets the target; deselecting returns to Global.
- Gates: `check:masks`, `check:local-detail`, `check:object`, `check:people` keep every assertion
  that is about masks; assertions that found sliders in the old block are **moved** to find them
  through the target bar (G7: none deleted, counts reported before and after). A new
  `check:mask-layers` asserts: selecting a mask relabels the target bar; a curve point, an HSL band,
  a grading wheel and a LUT set on a mask change pixels inside the coverage and not outside
  (sampled from the preview); global-only controls are disabled; `Esc` returns to Global;
  eight masks can be added and a ninth cannot; `check:edit-layout` still finds nothing clipped at
  1024 px.
- **As built (ML-3):** `useEditTarget(recipe, selectedMask)` in `frontend/rollchrome/src/views/edit/target.ts`
  exposes a single reactive target object with writable computed getters/setters matching the
  existing section field names (`exposure`, `curves`, `hsl`, `lut`, `detail`, `vignette`, `grain`,
  etc.), plus `resetDetail()` and `applyWhiteBalancePick()` so nothing outside `target.ts` branches
  on where a tool value lives. `EditTargetBar.vue` sits above the tool tabs (`Global` or `Editing
  mask <name>` + `Global` button) and `.adjustment-panel--mask-target` highlights the panel border
  with `--accent`. Global-only controls (`GeometrySection`, Auto Tone, `PresetBar` apply/copy/paste/save
  and `⌘C`/`⌘V` shortcuts) are disabled with `title="Global only"` while a mask is targeted;
  `preset-menu-btn` and `reset-all-btn` remain enabled. `check:mask-layers` verifies all 21 UI and
  recipe/save-payload assertions against the edit harness (pixel-level mask rendering was already
  verified in ML-2's `mask_layer_render_tests.rs`).

### `ML-4` · Documents and the Mac check
`edit-plan.md` Round 3 decision 3 marked superseded with a link here; the `masks.rs` module comment;
`CLAUDE.md`'s status line and gate counts; a new **MV-48** in
`docs/rollchrome/manual-verification.md`: on the Mac Studio, a sky mask with its own LUT and
grading over a different global LUT, exported, compared against the preview.

### `ML-5` · Faster previews with layered masks (core, front end)

Asked for by the owner on 2026-12-21 after ML-2's numbers. The architect measured on the M4 Pro:
compiling eight masks' tables costs about 1.5 ms of a 373 ms settle, so caching the compiled
tables, as first suggested, would gain nothing. The cost is each layer's per-pixel work. The owner
chose both of these remedies, preview only, with export left exact:

- **A smaller drag frame** (960 px rather than 1280) while dragging, whenever a mask carries layer
  tools.
- **One baked 33³ table per mask** for curves, grading and LUT together, when a mask has two or more
  of them. It is kept in the session until that mask's settings change.

Brief: [`ML-5`](../briefs/ML-5.md).
- **As built (ML-5):** `PreviewSession` builds a fourth `drag_light_linear` proxy at
  `DRAG_LIGHT_MAX_EDGE = 960` alongside `drag_linear`, selected via `drag_uses_light_proxy`
  whenever a `Drag` render or `mask_coverage` call has an active mask carrying a non-identity
  layer. An internal `ProxyLevel` (`Drag`, `DragLight`, `Settle`, `Full`) isolates geometry,
  detail, local detail and brush caches between 1280 and 960; `stored` auto-mask rasters remain
  resolution-independent in stored-frame coordinates. `BakedDisplayColour` in `media/edit/layers.rs`
  bakes curves → grading → LUT into a 33³ RGB lattice with trilinear sampling when a mask has two
  or more of those tools, sharing `eval_display_colour` with the exact path and cached in
  `PreviewSession::baked_display_cache` across all preview stages (export passes `None`). On an
  off-lattice 64³ grid (`sample_curves()` + `sample_grading()` + `warm_lut` at 0.8), 33³ trilinear
  measures max RGB `[4.83, 1.88, 1.72]/255` and mean `[0.157, 0.053, 0.090]/255`. `Edit.vue`
  derives full-resolution content size directly from `frameToStored` rather than `getProxyLongEdge`.
  Reviewer's medians on mains power, alternating with `main` (ML-5 review): 8 masks Drag about 42 % of `main` (95–102 → 41–42 ms), Settle about 67 % (402–405 → 269–274 ms); one mask after release unchanged (about 40 ms). Implementer's run on battery: 8 masks steady-state Drag p95
  `113.99 → 49.52 ms` (43.4 % of `main`), Settle p95 `414.36 → 316.31 ms` (76.3 %); dragging mask
  0's grading (8 masks) Drag p95 `108.00 → 67.26 ms` (62.3 %), Settle p95 `446.79 → 304.31 ms`
  (68.1 %).

## Decisions (owner, 2026-12-19)

- **D1 — layer semantics: on top.** A mask's tools act on the global result inside the mask.
- **D2 — no speed budget for layered masks.** Measured and reported, not asserted; existing budgets
  for no masks and slider-only masks stay.
- **D3 — looks go into the mask too.** Glow and halation are local (decision 5).
- **D4 — eight masks.** `MASK_LIMIT` 4 → 8.
- **D5 — everything into the mask but the crop** (decision 4): vignette, grain, noise reduction
  and sharpening included.
