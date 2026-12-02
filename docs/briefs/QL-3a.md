# `QL-3a` · Rounded: the shape tokens and the shared components, both applications

> **Status:** briefed
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-3a` · **Branch:** `ql-3a`,
> cut from `main` after this brief (after `ql-1c` is merged, if it is still open)

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules**, **Gates**, and **The design language** (its radius and shadow rules are the ones
  this step changes).
- `docs/rollchrome/ql-3-design-note.md`, all of it, including **The owner's decisions** at the end.
- `frontend/shared/src/ui/styles/` (`tokens.css`, `base.css`, `components.css`) and `frontend/shared/src/ui/README.md`.
- `frontend/rollchrome/src/components/` (`AdjustmentSlider.vue`, `CollapsibleSection.vue`, `Filmstrip.vue`,
  `LutPicker.vue`, `PresetBar.vue`, `CurveEditor.vue`, `Histogram.vue`) and `frontend/rollchrome/src/App.vue`
  (the screen navigation).
- `frontend/web/src/App.vue` and `frontend/desktop/src/` for where the shared styles reach the other two front ends.

### Goal

The owner chose the QL-3 design: **Rollchrome's colours and letters, Qlick Lab's shape.** Their decisions
(2026-12-02):

- **Both applications.** Rollchrome and PhotoTools (the web app, and the desktop ingest app, which shares the
  styles) take the new shape.
- **Always rounded corners**, everywhere, Edit and Batch included. Only the picture itself stays square.
- **One drop shadow**, behind floating panels only.
- **Develop's inspector in three tabs** (Look · Light · Output), as in the mockup. That is QL-3b; this step builds
  what it needs.

QL-3a changes the **tokens and the shared components only**. No screen is re-laid out here. Every screen changes
shape and keeps its layout, so every existing layout check must still pass unchanged.

### Change

**1. Tokens, `frontend/shared/src/ui/styles/tokens.css`.**

- **The radius scale** replaces `--radius-none` / `--radius-pill: 2px`:

  | Token | Value | For |
  |---|---|---|
  | `--radius-none` | 0 | the picture: photographs, previews, the histogram's plot, the curve's plot, crop and mask overlays, filmstrip images |
  | `--radius-sm` | 6px | inputs, selects, textareas, small buttons, chips, number fields, directory rows |
  | `--radius-md` | 10px | cards, sections, panels, thumbnails' frames and selection rings |
  | `--radius-lg` | 14px | floating panels, modals, drawers, the lightbox frame |
  | `--radius-pill` | 999px | primary and secondary action buttons, segmented controls, slider thumbs and tracks, toggles, badges, the screen switch |

  `--radius-pill` changes meaning (2 px → 999 px). Find every use before changing it and decide per use which token
  it should become; list them in the report.
- **The glass:**
  - `--glass: rgba(17, 17, 24, 0.72)`;
  - `--glass-blur: blur(20px) saturate(140%)`;
  - `--glass-edge: 1px solid rgba(200, 200, 232, 0.10)`;
  - `--glass-highlight: inset 0 1px 0 rgba(240, 240, 255, 0.06)`.
- **`--lift: 0 12px 40px rgba(0, 0, 0, 0.45)`**, the one shadow. Comment it: floating panels only (the owner,
  2026-12-02), because glass over a dark photograph does not separate by its edge alone.
- **Tracks**, beside `--channel-*`, because they show data and stay the same in light mode:
  - `--track-temperature: linear-gradient(90deg, #4d8dff, #c8c8e8, #ffb347)`;
  - `--track-tint: linear-gradient(90deg, #3ddc84, #c8c8e8, #ff4dd2)`.
- **`--changed: var(--amber)`**, for a value moved from its default.
- **Light theme:** `--glass: rgba(218, 218, 232, 0.78)`, `--glass-edge: 1px solid rgba(26, 26, 38, 0.12)`,
  `--lift: 0 12px 40px rgba(10, 10, 15, 0.18)`.
- Replace the header comment's *"Above 2px is prohibited (§10)"* and *"never a shadow"* with the new rules, and
  their reason.

**2. Shared component styles, `components.css`.**

- `button`: `--radius-sm`. `.primary` and `.secondary` become pills (`--radius-pill`, 44 px tall), and `.primary` is
  filled phosphor with dark text and the phosphor glow, as in the mockup. `.ghost` stays square-cornered to
  `--radius-sm`, transparent. `.danger` is a pill, outlined neon red.
- Inputs, selects and textareas: `--radius-sm`, 16 px font kept, 40 px min height kept.
- Checkboxes and radios: `--radius-sm` box for the checkbox; radios are round.
- `.badge`: pill.
- `.panel`: `--radius-md`.
- New **`.panel--floating`**: `--radius-lg`, background `--glass` with `backdrop-filter: var(--glass-blur)`,
  border `--glass-edge`, and `box-shadow: var(--lift), var(--glass-highlight)`. It is the only class allowed to use
  `--lift`.
- New **`.section`**: a card (`--radius-md`, `--bg-panel`, hairline edge). Its head `.section__head` is Share Tech
  Mono, 11 px, letter-spacing 2 px, `--text-muted`. `.section__dot` is a 6 px round `--changed` dot with the amber
  glow.
- `.entries` / `.entry` rows (directory listings) and `.crumbs`: `--radius-sm` on the hover and selected states.
- Focus rings follow the element's radius (`outline` with `outline-offset: 2px` keeps them right).

**3. One new shared component, `frontend/shared/src/ui/components/SegmentedControl.vue`.**

- Transport-free, as the README requires: props `options: { value: string; label: string; disabled?: boolean }[]`,
  `modelValue: string`, `label: string` (its accessible name); it emits `update:modelValue`.
- Markup: a `role="radiogroup"` (or `tablist` when a prop `role="tabs"` is given) of real `<button>`s.
  - Arrow keys move between options, as a radio group does.
  - Pill shape, `--bg` well, the selected option filled `--accent` with `--bg` text.
  - Each option is at least 40 px tall on the web app (the `check:layout` rule) and 32 px in Rollchrome (desktop
    only). Use a `size` prop, `'md' | 'sm'`.
- QL-3b uses it for Look · Light · Output and the grain and format choices. In this step it replaces **only**
  Rollchrome's screen navigation in `App.vue` (Develop · Edit · Batch), as in the mockup's top bar.
  Nothing else is migrated here (G11).

**4. Rollchrome's components.**

- **`AdjustmentSlider.vue`:**
  - a 4 px pill track, and a 16 px round thumb in `--white` with a 2 px `--bg` ring;
  - the filled part `--accent`;
  - a new optional prop `track: 'fill' | 'temperature' | 'tint'` (default `'fill'`) that paints
    `--track-temperature` or `--track-tint` instead;
  - a value different from `defaultValue` is shown in `--changed`, underlined.

  Wire `track` only where those sliders already exist: Develop's Temperature and Tint (QL-2), and Edit's, if Edit
  has Temperature and Tint sliders. Nothing else changes in behaviour.
- **`CollapsibleSection.vue`:** uses `.section`. Add an optional `changed: boolean` prop that shows `.section__dot`,
  but do not wire it anywhere yet (QL-3b does, in Develop). Edit is frozen.
- **`Filmstrip.vue`:** the frame `--radius-md` with the selection ring following it. The image inside stays
  `--radius-none`.
- **`LutPicker.vue`, `PresetBar.vue`:** controls take the shared styles. Any local square-corner overrides are
  removed.
- **`Histogram.vue`, `CurveEditor.vue`, `CropOverlay.vue`, `MaskOverlay.vue`, `ColorWheel.vue`:** the plot or
  picture stays square (or round, for the wheel). A container around it takes `--radius-md`.

**5. Every other `border-radius` and `box-shadow` in `frontend/*/src`** (shared, web, desktop, rollchrome): a token
from the scale, `0` on the picture, or `50%` on a circle. A `box-shadow` may only be a glow token, a focus ring,
`--glass-highlight`, or `--lift` inside `.panel--floating`. List each changed site in the report, by file.

**6. A check that keeps the rule: `frontend/shared/scripts/check-shape.mjs`**, run as
`npm --prefix frontend/shared run check:shape`.

- It scans `frontend/{shared,web,desktop,rollchrome}/src/**/*.{css,vue}` for `border-radius` and `box-shadow`
  declarations.
- It fails on:
  - a radius that is not `var(--radius-*)`, `0` or `50%`;
  - a box-shadow that is not `none`, `var(--glow-*)`, `var(--glass-highlight)`, a focus-ring form (`0 0 0 Npx`
    with a token colour), or `var(--lift)` inside a `.panel--floating` rule;
  - any raw hex in a `.vue` `<style>` block outside `tokens.css`, which repeats an existing rule (§9.1) that
    nothing yet checks.
- It prints each failure with file and line, and a count.

**7. Docs.**

- `frontend/shared/src/ui/README.md`: the shape rules, `SegmentedControl`, `.panel--floating`, `.section`.
- **Do not edit `CLAUDE.md`.** The architect rewrites its design-language section on approval.

### Do not touch

- Any screen's layout, order of controls, behaviour or copy. Develop's re-layout is QL-3b.
- The scanlines: still one `body::after`.
- Fonts, colours (except the new tokens above), the 16 px control font, the 40 px control minimum on the web app.
- Rust: nothing.

### Acceptance

- [ ] **`check:shape` passes**, and it fails when given a planted `border-radius: 4px` and a planted
  `box-shadow: 0 2px 4px #000` (show both runs in the report, then remove the plant).
- [ ] **Every layout and behaviour check passes unchanged.** None is edited, except `check:shell` if the screen
  switch's selector changed; then show the diff.
  - Rollchrome: `check:shell`, `check:edit-layout`, `check:batch-layout`, `check:strip`, `check:edit-folder`,
    `check:develop`, `check:edit`, `check:bulk-lut`, `check:viewing`, `check:colour`, `check:history`,
    `check:versions`, `check:detail`, `check:export`, `check:point`, `check:masks`, `check:local-detail`,
    `check:object`, `check:people`.
  - Web: `check:layout` (10 routes at 390 px, controls ≥ 40 px) and `check:ingest`.
- [ ] **`SegmentedControl`:**
  - the screen switch works with the mouse and with arrow keys, and Tab reaches it;
  - `check:shell` still finds Develop, Edit and Batch;
  - its harness assertion (new, in `check:shell`) checks `aria-checked` or `aria-selected` follows the click.
- [ ] **Screenshots for the owner**, in `frontend/rollchrome/layout-proof/ql3a/` and `frontend/web/layout-proof/ql3a/`:
  - Rollchrome Develop, Edit and Batch at 1440 px;
  - web: two tool routes at 1280 px and 390 px.

  Name the files in the report.
- [ ] **No raw hex** added outside `tokens.css`; `check:shape` proves it.
- [ ] Counts before → after for every front-end check that counts.

### Gates

```sh
npm --prefix frontend/shared run build
npm --prefix frontend/shared run check:shape          # new
npm --prefix frontend/web run typecheck
npm --prefix frontend/web run build
npm --prefix frontend/web run check:transport
npm --prefix frontend/web run check:layout
npm --prefix frontend/web run check:ingest
npm --prefix frontend/desktop run typecheck
npm --prefix frontend/desktop run build
npm --prefix frontend/desktop run check:transport
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
# and every Rollchrome check listed in Acceptance
cargo build --workspace     # the desktop apps embed the built front ends
```

No Rust tests are needed: nothing in Rust changes. Say so if that turns out false.

**Battery and compute:** before any run longer than a minute, `pmset -g batt | head -1`. On battery below 30%, stop
and ask. The browser checks are many: run them on AC.

### Report back

In **Report** below:

- what you did, file by file;
- every `--radius-pill` use and what it became;
- every changed `border-radius` and `box-shadow` site;
- the two planted `check:shape` failures;
- the screenshots' paths;
- every gate's actual output;
- anything you could not verify.

Do not tick the acceptance boxes above; the review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect.*
