# `ML-3` · Select a mask, then use the normal tools

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/mask-layers-plan.md`](../rollchrome/mask-layers-plan.md), step `ML-3` · **Branch:** `ml-3`, cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

### Read first

- `CLAUDE.md` — **Ground rules**, **Gates**, and **The design language** (tokens only, radii from
  the scale, the 32 px compact rule inside Edit's adjustment panel).
- `docs/rollchrome/mask-layers-plan.md`, all of it, then `docs/briefs/ML-1.md` and `ML-2.md` (the
  data the screen now edits: `Mask.adjustments`, `Mask.detail`, `Mask.layer`).
- `frontend/shared/src/ui/README.md` (the front-end boundary).
- `frontend/rollchrome/src/views/Edit.vue`: `editTabOptions` and `maskActive` (the tab lock, around
  line 90), the `watch(selectedMaskId, …)` that forces the Masks tab (around 3373), the Masks tab
  panel and its `mask-editing` block (around 5108–5550), `setMaskLocal`, `setMaskDetail`,
  `normaliseMask`, `cleanRecipeForSave`, `createIdentityRecipe`, the Escape handling, and every
  handler the sections call (`onRecipeValueInput/Change`, `onCurvesInput/Change`,
  `onHsl…`, `onBw…`, `onPointColour…`, `onGrading…`, `setLut`, `setLutIntensity`,
  `onLooksSlider…`, `setToneMapper`, `onDetailSlider…`, `toggleHotPixels`, `onPresence…`,
  `onVignette…`, `onGrain…`, the white-balance and point-colour eyedroppers, `triggerAutoTone`).
- `frontend/rollchrome/src/views/edit/context.ts` and every `*Section.vue` in that folder: today
  each section binds to `recipe` and is hidden with `v-show="!selectedMask"`.
- `frontend/rollchrome/src/api.ts`: `Mask`, `LocalAdjustments`, `LocalDetail`, `MaskLayer`.
- The checks named under *Existing checks* below, and `scripts/edit-harness/` (the stub).

### Goal

The owner, 2026-12-19: *"I don't want tools inside the mask, I want to be able to select the mask
and then apply the normal tools."* Today selecting a mask locks the panel to the Masks tab,
disables Light, Colour and Detail ("Finish editing the mask first"), hides every section, and shows
a separate block of fourteen mask sliders. After this step, **selecting a mask makes the normal
Light, Colour and Detail tabs edit that mask**: the same sections, sliders, curve, HSL bands,
grading wheels, LUT picker, looks, detail and effects, each change landing in the selected mask
(ML-1 stored them, ML-2 renders them). The separate slider block goes away; the Masks tab keeps
only what defines the selection.

### The design, which is not optional

1. **The target.** The selected mask is the edit target; no mask selected means **Global**. One
   source of truth: `selectedMaskId`. Selecting a mask (list row, pin on the photograph, or adding
   one) **does not change the tab and does not disable any tab**. Remove the tab lock
   (`maskActive` titles and `aria-disabled`) and the watcher that forces the Masks tab.
2. **The target bar.** Above the tool tabs, always visible, `data-testid="edit-target"`: reads
   **Global** when nothing is selected, otherwise **Editing mask** and the mask's name
   (`data-testid="edit-target-name"`), and a button **Global** (`data-testid="edit-target-global"`)
   that deselects. While a mask is targeted the adjustment panel carries a class
   (`adjustment-panel--mask-target`) whose border uses the accent token, so a change is never made
   to the wrong layer by mistake. Tokens only, radii from the scale, controls at least 32 px
   (the compact rule, this is inside the adjustment panel).
3. **One mapping, in one module.** New `frontend/rollchrome/src/views/edit/target.ts` exports a
   composable (for example `useEditTarget(recipe, selectedMask)`) that returns a reactive object of
   the **same field names** the sections bind to today (`exposure`, `curves`, `hsl`, `lut`, …), whose
   getters read and setters write the global recipe or the selected mask according to the table
   below. Sections bind to it instead of `recipe`; the handlers in `Edit.vue` write through it.
   Nothing else in the code decides where a value goes.

   | Section · control | Global field | Mask field |
   |---|---|---|
   | Basic: exposure, contrast, highlights, shadows, whites, blacks, temperature, tint, saturation, vibrance, brightness | `recipe.<name>` | `mask.adjustments.<name>` |
   | Basic: hue | `recipe.hue` | `mask.layer.hue` |
   | Presence: clarity, texture, dehaze | `recipe.detail.<name>` | `mask.detail.<name>` |
   | Tone curve | `recipe.curves` | `mask.layer.curves` |
   | HSL bands · B&W toggle and mix · point colours | `recipe.hsl` · `recipe.black_and_white` · `recipe.point_colours` | `mask.layer.hsl` · `mask.layer.black_and_white` · `mask.layer.point_colours` |
   | Colour grading | `recipe.grading` | `mask.layer.grading` |
   | Look: LUT and intensity · glow, halation, tone mapper | `recipe.lut`, `recipe.lut_intensity` · `recipe.looks` | `mask.layer.lut`, `mask.layer.lut_intensity` · `mask.layer.looks` |
   | Detail: sharpening amount | `recipe.detail.sharpen_amount` | shown as `detail.sharpen_amount + detail.sharpness × 1.5`; a change writes `sharpen_amount` to the new value and `sharpness` to 0 (the same total, one field) |
   | Detail: radius, masking | `recipe.detail.sharpen_radius/masking` | `mask.detail.sharpen_radius/masking`; shows the global value while unset, and the first change sets the mask's own |
   | Detail: noise luminance, colour · hot pixels | `recipe.detail.noise_*` · `recipe.detail.hot_pixels` | `mask.detail.noise_*` · `mask.detail.hot_pixels` |
   | Effects: vignette · grain | `recipe.vignette` · `recipe.grain` | `mask.layer.vignette` · `mask.layer.grain` |

4. **A mask shows its own values.** With a mask targeted, every slider shows the mask's own value
   — 0, or an empty curve, means "nothing on top of the global result" — never the sum with the
   global one. Ranges are the global sliders' ranges.
5. **Global only.** With a mask targeted these are visible but disabled, each with the title
   `Global only`: the Geometry section's controls (crop, aspect, straighten, rotate, flip), Auto Tone,
   the preset bar's apply, paste and save, and copy. The History tab (history, snapshots,
   versions) stays enabled and acts on the whole photograph, as it does today.
6. **Eyedroppers.** White balance with a mask targeted writes the mask's `temperature` and `tint`
   so that global + mask equals what the eyedropper computed (mask = picked − global). The point
   colour eyedropper adds the point to the target's point colours.
7. **Reset.** A section's reset with a mask targeted resets only that section's mask fields.
8. **History.** Each slider release with a mask targeted is one undo step labelled `Masks`, as mask
   changes are today; undo and redo restore the mask's value and keep the target.
9. **The Masks tab.** Keeps the add buttons, the list (select, enable, invert, delete), and — for the
   selected mask — the shape block (`data-testid="mask-editing"`, keep the id): name, opacity,
   feather, range controls, components, brush, refine object, overlay, **Done**. Remove from it the
   ten `mask-<name>` adjustment sliders and the four `mask-detail-controls` sliders, and the
   `global-put-away` note (it is no longer true).
10. **Done and Esc.** **Done** and the target bar's **Global** deselect (target → Global). Escape
    keeps its order: first it stops painting or an eyedropper, then it deselects the mask.
11. **Eight masks.** `MASK_LIMIT` becomes 8.
12. **Saving.** `normaliseMask` and `cleanRecipeForSave` keep every field this screen now writes
    (`adjustments.brightness`, the new `detail` fields, `layer`), and a mask whose layer is all at
    rest sends no `layer`. `createIdentityRecipe` writes version 4 (it says 2; core normalises,
    but the screen should not claim an old version).

### Change

- **New `frontend/rollchrome/src/views/edit/target.ts`** — design 3, with a comment saying why
  there is one mapping (two places deciding where a value goes would disagree).
- **New `frontend/rollchrome/src/views/edit/EditTargetBar.vue`** — design 2.
- **`Edit.vue`** — design 1, 5–12: remove the tab lock and the forced tab, route every handler
  through the target, Global-only disabling, the target bar above the tabs, the panel class, the
  Masks tab trimmed, `MASK_LIMIT = 8`.
- **`context.ts`** — the target object and whatever the bar needs; remove what only the old
  slider block used.
- **Every `*Section.vue` in `views/edit/`** — drop `v-show="!selectedMask"`; bind to the target;
  Geometry's controls disabled with `Global only` while a mask is targeted.
- **`scripts/check-mask-layers.mjs`** (new) and `"check:mask-layers"` in `package.json` — the
  acceptance below, against the edit harness. Extend the harness stub only as far as the new
  check needs, without changing what any existing check sees.
- **The existing checks listed below** — only the changes listed there.
- **`CLAUDE.md`** — the new gate in the front-end list and in the list of checks that drive
  Chromium. **`docs/rollchrome/mask-layers-plan.md`** — status line, and an "As built" note under
  ML-3 for anything that departs from this brief.

### Existing checks: what changes, and only that

These checks assert the screen the owner has now replaced. Each change below **replaces an
assertion of the old design with an assertion of the new one**; nothing else in these scripts
changes, and every other assertion stays as it is (G7). Report each script's assertion count
before and after.

1. `check-edit.mjs`, the block "a selected mask takes the panel, and Done or Esc give it back"
   (around 2160–2240). Old claims: Basic and Effects hidden, the put-away note shown, the slider
   block at the top of the panel, the mask's Exposure set through `mask-exposure-number`. New claims:
   after adding a radial mask the target bar reads `Radial 1`; Basic and Effects are **shown**;
   setting Exposure through the **Light tab's** `exposure-number` to 0.8 gives
   `masks[0].adjustments.exposure === 0.8` and global exposure 0; **Done** sets the target bar to
   Global and keeps the mask; Escape stops painting first and deselects second (unchanged claim).
   The screenshot `edit-mask-editing.png` is kept, of the new screen.
2. `check-edit.mjs` around 1778: the mask's exposure is set through the Light tab's
   `exposure-number` while the mask is targeted, instead of `mask-exposure-number`. Same claim.
3. `check-masks.mjs` assertion 14 (UI-17 tab lock). New claims: with the Light tab active, clicking
   a mask's pin keeps Light active, no tab has `aria-disabled="true"`, and the target bar shows the
   mask; Done returns it to Global.
4. `check-masks.mjs` around 642, the mask limit: 4 → 8 (eight masks can be added, the add buttons
   are disabled at eight).
5. `check-history.mjs` assertion 7: it detects "a mask is selected" through `global-put-away`;
   detect it through the target bar instead. Same claim (undoing a mask's creation deselects it).
6. `check-local-detail.mjs`: its claims about a mask's clarity, texture, dehaze and sharpness move
   to the **Presence** section's `clarity`, `texture`, `dehaze` and the **Detail** section's
   sharpening Amount, with the mask targeted. Where it asserted the `mask-sharpness` range 0..100,
   assert the Amount range 0..150 and that a change writes `detail.sharpen_amount` with
   `detail.sharpness` 0. The control-size assertion (assertion 8) measures the new controls at the
   compact rule's 32 px, since they are now the editing panel's sliders.

If another existing check fails because it relied on the old screen, **stop and ask** before
changing it.

### Do not touch

- `SPECIFICATION.md` (G9). Any Rust crate: the core already stores and renders everything (ML-1,
  ML-2). The Develop and Batch screens. `frontend/shared/` except to read it.
- What the global tools do with no mask selected: every check that does not involve a mask passes
  unchanged.
- No new dependency (G8).

### Acceptance

- [x] `check:mask-layers` asserts all of these, numbered so, and passes; each failure names its
      number. "Renders" means the recipes the harness stub records for render requests.
  1. With no mask selected the target bar reads Global; adding a radial mask keeps the current tab
     and the bar reads its name.
  2. With a mask targeted, Light, Colour and Detail are enabled and their sections visible, and the
     panel has `adjustment-panel--mask-target`.
  3. Exposure, Brightness and Hue moved on the Light tab land in `masks[0].adjustments.exposure`,
     `.brightness` and `masks[0].layer.hue`; the global values stay 0.
  4. A tone-curve point added with the mask targeted lands in `masks[0].layer.curves`, and the
     global `curves` stays absent or identity.
  5. An HSL band change, B&W on, and a point colour land in `layer.hsl`, `layer.black_and_white`
     and `layer.point_colours`.
  6. A grading wheel change lands in `layer.grading`.
  7. Choosing a LUT and setting its intensity lands in `layer.lut` and `layer.lut_intensity`; the
     global `lut` is unchanged.
  8. Glow and the tone mapper land in `layer.looks`.
  9. Clarity, Dehaze, noise luminance, sharpening Amount and Radius land in `masks[0].detail`
     (Amount as `sharpen_amount` with `sharpness` 0; Radius as `sharpen_radius`).
  10. Vignette amount and grain amount land in `layer.vignette` and `layer.grain`.
  11. Every slider shows the mask's own value: with global Exposure 1.0 and nothing set on the mask,
      the targeted Exposure reads 0.
  12. Switching the target between two masks and Global shows each one's own values.
  13. Geometry's controls, Auto Tone, preset apply/paste/save and copy are disabled with the title
      `Global only` while a mask is targeted, and enabled again at Global.
  14. The white-balance eyedropper with a mask targeted sets the mask's temperature and tint so
      global + mask equals the picked values.
  15. A section reset with a mask targeted resets only that mask's fields of that section.
  16. One slider release is one undo step labelled `Masks`; undo restores the mask's value and the
      target stays on the mask.
  17. The Masks tab has no `mask-exposure`, `mask-clarity` or other adjustment slider, and no
      `global-put-away`; the shape block (`mask-editing`) is there for the selected mask.
  18. Done and the target bar's Global button return the target to Global; Escape stops painting
      first, then deselects.
  19. Saving a photograph with a targeted LUT, curve and clarity on a mask writes them in the save
      payload; a mask with nothing in its layer sends no `layer`.
  20. Eight masks can be added; the add buttons are disabled at eight.
  21. The target bar and its button are at least 32 px tall; nothing in the adjustment panel is
      clipped at 1024 × 768 with a mask targeted. Screenshot to `layout-proof/`.
- [x] The six existing-check changes above, and no others; before/after assertion counts reported
      for each changed script.
- [x] Every Rollchrome check passes; Rust gates unchanged (no Rust is touched, so the Rust counts
      stay 1309 / 546 / 594 / 605 / 618 / 632 / 26 / 33 / 8).

### Gates

```sh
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
npm --prefix frontend/rollchrome run check:mask-layers      # new: 21 assertions
cargo fmt --all --check
cargo test --no-fail-fast --workspace                      # 1309 (7 ignored), unchanged
```

### Report back

In **Report** below: what you did; anything that deviates from this brief, and why; **every file
changed and why**; the **actual output** of every gate; for each changed existing check, the
assertion count before and after and what each changed assertion now claims; and anything you
could not verify, said plainly. Do not change product behaviour to get a check through, and do not
shape the stub to produce the answer a check wants. Name a commit only if `git cat-file -t`
confirms it exists. Do not tick the acceptance boxes; the review does that.

---

## Report

**Branch:** `PabloGTUOC/ml-3` (cut from `main` at `6b56850`, confirmed via `git cat-file -t 6b56850` → `commit`).

### What was done

- Added `frontend/rollchrome/src/views/edit/target.ts` exporting `useEditTarget(recipe, selectedMask)` plus shared identity/rest helpers (`isMaskLayerAtRest`, `isMaskDetailAtRest`, `ZERO_LOCAL_ADJUSTMENTS`, `ZERO_LOCAL_DETAIL`, and default factories). It exposes a single reactive target object with writable computed getters/setters matching the existing section field names (`exposure`, `contrast`, `highlights`, `shadows`, `whites`, `blacks`, `brightness`, `temperature`, `tint`, `saturation`, `vibrance`, `hue`, `curves`, `hsl`, `black_and_white`, `point_colours`, `grading`, `lut`, `lut_intensity`, `looks`, `detail`, `vignette`, `grain`), plus `resetDetail()` and `applyWhiteBalancePick()` so no component or handler outside `target.ts` decides where a value goes.
  - On a mask, `detail.sharpen_amount` displays `sharpen_amount + sharpness × 1.5` and writes `sharpen_amount` with `sharpness = 0`.
  - On a mask, `detail.sharpen_radius` and `detail.sharpen_masking` show the global value while unset (`null`) and set the mask's own value on first change; `resetDetail()` resets them back to `null`.
  - White balance eyedropper on a mask computes `mask = picked - global` (clamped to `-100..100`) so `global + mask = picked`.
- Added `frontend/rollchrome/src/views/edit/EditTargetBar.vue` above the tool tabs (`data-testid="edit-target"`): reads `Global` when nothing is selected, or `Editing mask <name>` (`data-testid="edit-target-name"`) with a `Global` button (`data-testid="edit-target-global"`) that deselects. Uses tokens and `--radius-sm` only, with bar and button >= 32 px tall.
- Updated `frontend/rollchrome/src/views/Edit.vue`:
  - Removed the tab lock (`editTabOptions` no longer disables tabs or sets `Finish editing the mask first`) and removed the `watch(selectedMaskId)` jump to the Masks tab.
  - Added `adjustment-panel--mask-target` on `<aside class="adjustment-panel">` when a mask is targeted (border uses `var(--accent)`), and mounted `EditTargetBar` above the tool tabs.
  - Routed every Light, Colour and Detail tool handler, section reset, B&W toggle/mix (with per-target remembered mix), LUT picker, white-balance eyedropper, and point-colour eyedropper through `target`.
  - Guarded global-only actions when a mask is targeted: Auto Tone, Geometry controls, PresetBar apply/copy/paste/save, and `Meta+C`/`Meta+V` keyboard shortcuts. Kept `preset-menu-btn` and `reset-all-btn` enabled.
  - Trimmed the Masks tab's `mask-editing` block to shape/selection controls only (name, overlay toggle, brush, components, range controls, opacity, feather, refine object, Done), removing `global-put-away`, `MASK_SLIDERS`, `setMaskLocal`, `setMaskDetail`, and `mask-detail-controls`.
  - Raised `MASK_LIMIT` from `4` to `8`.
  - Updated `createIdentityRecipe` to write `version: 4`, `normaliseMask` to include `brightness: 0` and all 10 `LocalDetail` fields, and `cleanRecipeForSave` to omit `m.layer` when `isMaskLayerAtRest(m.layer)` and `m.detail` when `isMaskDetailAtRest(m.detail)`.
  - Ensured mask edits commit history steps labelled `Masks` (via `commitTargetChange`), keeping the mask targeted on undo/redo.
- Updated `frontend/rollchrome/src/views/edit/context.ts`, `PresetBar.vue`, `CollapsibleSection.vue`, and every `*Section.vue` in `frontend/rollchrome/src/views/edit/` to drop `v-show="!selectedMask"`, bind to `target`, and disable Geometry/Auto Tone/PresetBar global-only controls with `title="Global only"` while a mask is targeted.
- Updated the four existing check scripts with the six briefed changes plus the two architect-authorised `check-edit.mjs` changes (eight changes total; see *Existing check changes* below).
- Added `frontend/rollchrome/scripts/check-mask-layers.mjs` (21 assertions, including `Meta+V` no-op in assertion 13, screenshot to `layout-proof/mask-layers.png`) and registered `"check:mask-layers"` in `frontend/rollchrome/package.json`.
- Updated `CLAUDE.md` and `docs/rollchrome/mask-layers-plan.md`.

### Files changed and why

- `frontend/rollchrome/src/views/edit/target.ts` *(new)* — single reactive target mapping (`useEditTarget`) and identity/rest predicates (`isMaskLayerAtRest`, `isMaskDetailAtRest`).
- `frontend/rollchrome/src/views/edit/EditTargetBar.vue` *(new)* — always-visible target bar above the tool tabs.
- `frontend/rollchrome/src/views/Edit.vue` — removed tab lock and forced Masks tab switch, added target bar and `.adjustment-panel--mask-target`, routed all tool/reset/eyedropper handlers through `target`, disabled global-only actions and `Meta+C`/`Meta+V` while a mask is targeted, removed mask slider block and `global-put-away`, raised `MASK_LIMIT = 8`, `createIdentityRecipe` version `4`, and cleaned at-rest `layer`/`detail` on save.
- `frontend/rollchrome/src/views/edit/context.ts` — exposed `target` and `isMaskTargeted` on `EditContext`; narrowed `onDetailSliderInput`/`Change` key type to `Exclude<keyof Detail, 'hot_pixels'>`.
- `frontend/rollchrome/src/components/PresetBar.vue` — added `globalOnly` prop disabling `preset-select`, `copy-settings-btn`, `paste-settings-btn`, and `preset-save-btn` with `title="Global only"`, keeping `preset-menu-btn` and `reset-all-btn` enabled.
- `frontend/rollchrome/src/components/CollapsibleSection.vue` — added optional `resetDisabled` and `resetTitle` props so Geometry's Reset button is disabled with `title="Global only"` while keeping the Geometry collapsible header expandable to inspect its controls.
- `frontend/rollchrome/src/views/edit/BasicSection.vue`, `PresenceSection.vue`, `ToneCurveSection.vue`, `HslSection.vue`, `ColourGradingSection.vue`, `LookSection.vue`, `DetailSection.vue`, `EffectsSection.vue` — removed `v-show="!selectedMask"` and bound controls to `target`; disabled `auto-tone-btn` with `title="Global only"` when `isMaskTargeted`.
- `frontend/rollchrome/src/views/edit/GeometrySection.vue` — removed `v-show="!selectedMask"` and disabled all Geometry controls (crop, aspect, straighten, rotate, flip, reset) with `title="Global only"` when `isMaskTargeted`.
- `frontend/rollchrome/src/views/edit/HistorySection.vue`, `SnapshotsSection.vue`, `VersionsSection.vue` — removed `v-show="!selectedMask"` so History remains visible and active while a mask is targeted.
- `frontend/rollchrome/scripts/check-mask-layers.mjs` *(new)* — 21 numbered ML-3 acceptance assertions against the edit harness (no changes to `stub-api.ts` needed).
- `frontend/rollchrome/package.json` — registered `"check:mask-layers"`.
- `frontend/rollchrome/scripts/check-edit.mjs`, `check-masks.mjs`, `check-history.mjs`, `check-local-detail.mjs` — the eight authorised existing-check updates (see table below).
- `CLAUDE.md` — added `check:mask-layers` to the front-end gate list and Chromium screenshot list.
- `docs/rollchrome/mask-layers-plan.md` — updated status line to `ML-3 reported` and added an `As built (ML-3)` note.
- `docs/briefs/ML-3.md` — filled in this **Report**.

### Deviations (all architect-authorised)

1. **Branch name:** Committed on the worktree's existing branch `PabloGTUOC/ml-3` (cut from `main` at `6b56850`), rather than creating a separate `ml-3` branch.
2. **Two additional existing-check updates in `check-edit.mjs` (architect-authorised via reply `msg_4ad781efa1c6`):**
   - Lines 1872–1895: updated the 4-mask limit assertion block to 8 masks (loop 7 linear masks after 1 radial, assert count === 8, disabled, `mask-limit` shown, Reset All + Undo restores 8).
   - Lines 1853–1865: clicked `mask-done` before `Meta+c` on `mask_a.jpg` and after adding the radial mask on `mask_b.jpg` before `Meta+v`, because `Meta+C`/`Meta+V` are Global-only and now do nothing while a mask is targeted (also asserted in `check:mask-layers` assertion 13).
3. **`CollapsibleSection.vue`:** Added optional `resetDisabled` and `resetTitle` props (in `frontend/rollchrome/src/components/`, not `frontend/shared/`) so `GeometrySection` can disable its Reset button with `title="Global only"` while keeping the collapsible toggle usable.

### Existing check changes (before → after assertion counts)

| Script | Before (`6b56850`) | After (`PabloGTUOC/ml-3`) | Changed assertions (all 8 authorised) |
|---|---:|---:|---|
| `check-edit.mjs` | 145 failure checks (`PASSED all checks.`) | 145 failure checks (`PASSED all checks.`) | (1) Line 1778: mask exposure set through Light tab's `exposure-number` while mask targeted instead of `mask-exposure-number`. (2) Lines 1853–1865 *(authorised #8)*: deselect via `mask-done` before `Meta+c` and `Meta+v` since copy/paste shortcuts are Global-only; same claim (pasting keeps photograph's own masks). (3) Lines 1872–1895 *(authorised #7)*: mask limit 4 → 8 (add 7 linear to 1 radial, disabled at 8, Reset All + Undo restores 8). (4) Lines 2160–2240: target bar reads `Radial 1`, Basic and Effects shown, Light's `exposure-number` sets `masks[0].adjustments.exposure === 0.8` with global 0, Done returns target bar to `Global`, Esc stops painting first then deselects; `edit-mask-editing.png` updated. |
| `check-masks.mjs` | 15/15 assertions (52 checks) | 15/15 assertions (49 checks) | (5) Around line 642: mask limit 4 → 8 (add 7 masks to reach 8, all add buttons disabled, component add still enabled). (6) Assertion 14: clicking radial pin with Light active keeps Light active, no tab disabled / `aria-disabled="true"`, target bar reads `Radial 1`, Done returns target bar to `Global` (replaced 3 old tab-lock failure branches). |
| `check-history.mjs` | 16/16 assertions (47 checks) | 16/16 assertions (47 checks) | (7) Assertion 7: detects mask selection via `[data-testid="edit-target-name"]` / `[data-testid="edit-target"]` instead of removed `global-put-away`; same claim (undoing mask creation deselects it). |
| `check-local-detail.mjs` | 8/8 assertions (37 `assert.*`) | 8/8 assertions (42 `assert.*`) | (8) Assertions 1–8: moved from removed `mask-clarity`/`texture`/`dehaze`/`sharpness` to Presence (`presence-clarity`/`texture`/`dehaze`) and Detail (`detail-sharpen-amount`, range 0..150, asserting `sharpen_amount` set and `sharpness === 0`) with the mask targeted; assertion 8 measures all new controls at the 32 px compact panel rule and writes `layout-proof/local-detail.png`. |

### Gate outputs

#### Before (`main` at `6b56850`, measured prior to edits)

- `npm --prefix frontend/rollchrome run check:edit` — exit 0 (`PASSED all checks.`; Drag p95 = 10.4 ms, Settle p95 = 44.6 ms)
- `npm --prefix frontend/rollchrome run check:masks` — exit 0 (`15/15` assertions passed)
- `npm --prefix frontend/rollchrome run check:history` — exit 0 (`16 / 16` assertions passed)
- `npm --prefix frontend/rollchrome run check:local-detail` — exit 0 (`8` assertions passed)
- `cargo test --no-fail-fast --workspace` — exit 0 (**1309 passed, 0 failed, 7 ignored** across 51 test suites)

#### After (`PabloGTUOC/ml-3`)

- `npm --prefix frontend/shared run build` — exit 0 (`tsc` clean)
- `npm --prefix frontend/shared run check:shape` — exit 0 (`57 files`, `128 border-radius`, `15 box-shadow`, `3697 .vue style declarations`, `0 violations`)
- `npm --prefix frontend/rollchrome run typecheck` — exit 0 (`vue-tsc --build --force` clean)
- `npm --prefix frontend/rollchrome run build` — exit 0 (`139 modules transformed`, built in 804 ms)
- `npm --prefix frontend/rollchrome run check:transport` — exit 0 (`44 files`, no network / HTTP client)
- `npm --prefix frontend/rollchrome run check:edit` — exit 0 (`PASSED all checks.`; Drag p95 = 10.2 ms ≤ 50 ms, Settle p95 = 42.7 ms ≤ 120 ms)
- `npm --prefix frontend/rollchrome run check:bulk-lut` — exit 0 (`PASSED cleanly`)
- `npm --prefix frontend/rollchrome run check:develop` — exit 0 (`58 checks verified`)
- `npm --prefix frontend/rollchrome run check:viewing` — exit 0 (`18 viewing requirements`)
- `npm --prefix frontend/rollchrome run check:colour` — exit 0 (`11 colour tool checks`)
- `npm --prefix frontend/rollchrome run check:history` — exit 0 (`16 / 16` assertions)
- `npm --prefix frontend/rollchrome run check:versions` — exit 0 (`14/14` assertions)
- `npm --prefix frontend/rollchrome run check:detail` — exit 0 (`13/13` assertions)
- `npm --prefix frontend/rollchrome run check:export` — exit 0 (`11 browser assertions, Failures: 0`)
- `npm --prefix frontend/rollchrome run check:point` — exit 0 (`11/11` assertions)
- `npm --prefix frontend/rollchrome run check:masks` — exit 0 (`15/15` assertions)
- `npm --prefix frontend/rollchrome run check:local-detail` — exit 0 (`8` assertions)
- `npm --prefix frontend/rollchrome run check:object` — exit 0 (`15 assertions, 0 failures`)
- `npm --prefix frontend/rollchrome run check:people` — exit 0 (`7/7` assertions)
- `npm --prefix frontend/rollchrome run check:shell` — exit 0 (`154 assertions`)
- `npm --prefix frontend/rollchrome run check:edit-layout` — exit 0 (`135 assertions`; Basic sliders visible without scrolling: 6/12 at 1024×700, 8/12 at 1280×800, 12/12 at 1920×1080)
- `npm --prefix frontend/rollchrome run check:strip` — exit 0 (`72 assertions`)
- `npm --prefix frontend/rollchrome run check:edit-folder` — exit 0 (`42 assertions`)
- `npm --prefix frontend/rollchrome run check:batch-layout` — exit 0 (`64 assertions`)
- `npm --prefix frontend/rollchrome run check:mask-layers` — exit 0 (**21/21 assertions passed**; `layout-proof/mask-layers.png` verified)
- `cargo fmt --all --check` — exit 0 (clean)
- `cargo test --no-fail-fast --workspace` — exit 0 (**1309 passed, 0 failed, 7 ignored** across 51 suites; unchanged, zero Rust files touched)

### Unverified / Notes

- No Rust files or `frontend/shared/` source files were modified.
- `check:mask-layers` runs against the edit harness stub (`stub-api.ts`) and verifies all UI routing, target-bar, global-only disabling, history, save-payload, limit, and layout requirements; pixel-level layered rendering in `rollchrome-core` was verified in ML-2 (`mask_layer_render_tests.rs`). End-to-end visual inspection inside the Tauri desktop app on real photographs remains for ML-4 (`MV-48`).

---

## Review

*Written by the architect, after re-running the gates on the branch.*

**Approved** (2026-12-20), on `PabloGTUOC/ml-3` at `29131c1`.

What was checked:

1. **Gates re-run on the branch.** Shared build and `check:shape`; Rollchrome typecheck, build and
   `check:transport` clean. Every Rollchrome browser check passes: `check:edit`, `bulk-lut`,
   `develop` 58, `viewing` 18, `colour` 11, `history` 16, `versions` 14, `detail` 13, `export` 11,
   `point` 11, `masks` 15, `local-detail` 8, `object` 15, `people` 7, `shell`, `edit-layout` 135,
   `strip`, `edit-folder` 42, `batch-layout`, and the new `mask-layers` 21. `cargo fmt` clean and
   the workspace 1309 passed / 7 ignored: no Rust touched.
2. **Existing checks (G7).** Read the diff of all four changed scripts. Every change is one of the
   six listed in the brief or the two the architect authorised during the work (the eight-mask
   limit block in `check-edit.mjs`; deselecting before Cmd+C / Cmd+V there). Each replaced
   assertion claimed the old screen (Basic and Effects hidden, the put-away note, the tab lock, the
   mask's own slider block) and now claims the new one; the claims that survive the redesign — a
   mask's Exposure changes only the mask, Done and Escape leave the mask, undoing a mask's creation
   deselects it, pasting keeps a photograph's own masks, the limit disables every add button — are
   all still asserted. Assertion counts are unchanged (`masks` 15, `history` 16, `local-detail` 8).
3. **The design.** One mapping (`views/edit/target.ts`) decides where every control reads and
   writes; sections bind to it and no longer hide when a mask is selected. The sharpening Amount
   folds the legacy `sharpness` on read and writes one field. Global-only controls are disabled with
   the title, including the keyboard copy and paste. `MASK_LIMIT` is 8.
4. **The screen**, from `layout-proof/mask-layers.png`: the target bar reads *Editing mask Linear 8*
   with **Global** beside it, above enabled tabs; the panel border takes the accent; Copy and Paste
   are greyed; the Light tab shows Presence and the tone curve editing the mask.

Two component changes outside the listed files, both needed and accepted: `PresetBar.vue` gained a
`globalOnly` prop and `CollapsibleSection.vue` a disabled reset with a title.

Not verifiable here: the screen on the Mac with real photographs and the desktop's real LUT
library. That is MV-48 (ML-4).
