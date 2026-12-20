# `ML-3` · Select a mask, then use the normal tools

> **Status:** briefed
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

- [ ] `check:mask-layers` asserts all of these, numbered so, and passes; each failure names its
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
- [ ] The six existing-check changes above, and no others; before/after assertion counts reported
      for each changed script.
- [ ] Every Rollchrome check passes; Rust gates unchanged (no Rust is touched, so the Rust counts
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

*Written by the implementer.*

---

## Review

*Written by the architect, after re-running the gates on the branch.*
