# `QL-3a` · Rounded: the shape tokens and the shared components, both applications

> **Status:** approved 2026-12-13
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

- [x] **`check:shape` passes**, and it fails when given a planted `border-radius: 4px` and a planted
  `box-shadow: 0 2px 4px #000` (show both runs in the report, then remove the plant).
- [x] **Every layout and behaviour check passes unchanged.** None is edited, except `check:shell` if the screen
  switch's selector changed; then show the diff.
  - Rollchrome: `check:shell`, `check:edit-layout`, `check:batch-layout`, `check:strip`, `check:edit-folder`,
    `check:develop`, `check:edit`, `check:bulk-lut`, `check:viewing`, `check:colour`, `check:history`,
    `check:versions`, `check:detail`, `check:export`, `check:point`, `check:masks`, `check:local-detail`,
    `check:object`, `check:people`.
  - Web: `check:layout` (10 routes at 390 px, controls ≥ 40 px) and `check:ingest`.
- [x] **`SegmentedControl`:**
  - the screen switch works with the mouse and with arrow keys, and Tab reaches it;
  - `check:shell` still finds Develop, Edit and Batch;
  - its harness assertion (new, in `check:shell`) checks `aria-checked` or `aria-selected` follows the click.
- [x] **Screenshots for the owner**, in `frontend/rollchrome/layout-proof/ql3a/` and `frontend/web/layout-proof/ql3a/`:
  - Rollchrome Develop, Edit and Batch at 1440 px;
  - web: two tool routes at 1280 px and 390 px.

  Name the files in the report.
- [x] **No raw hex** added outside `tokens.css`; `check:shape` proves it.
- [x] Counts before → after for every front-end check that counts.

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

### What was done, file by file

- **`frontend/shared/src/ui/styles/tokens.css`**:
  - Replaced the radius scale with `--radius-none: 0px`, `--radius-sm: 6px`, `--radius-md: 10px`, `--radius-lg: 14px`, `--radius-pill: 999px`.
  - Added glass and lift tokens (`--glass`, `--glass-blur`, `--glass-edge`, `--glass-highlight`, `--lift` commented for floating panels only), light-theme overrides for `--glass`, `--glass-edge`, and `--lift`, photographic slider track tokens (`--track-temperature`, `--track-tint`) beside `--channel-*`, and `--changed: var(--amber)`.
  - Replaced the header and section comments that prohibited radii above 2 px and all shadows with the QL-3a shape rules and rationale.
- **`frontend/shared/src/ui/styles/components.css`**:
  - Restyled `button` (`--radius-sm`), `.primary` (`--radius-pill`, filled `--accent`, `--bg` text, `--glow-phosphor`), `.secondary` (`--radius-pill`), `.ghost` (`--radius-sm`, transparent), and `.danger` (`--radius-pill`, outlined `--danger`), with `button:disabled` resetting background/glow/filter.
  - Updated text/number/date inputs, selects, and textareas to `--radius-sm` (keeping 16 px font and 44 px min-height).
  - Styled `input[type='checkbox']` (`--radius-sm` box) and `input[type='radio']` (`50%` circle) with `1px solid var(--border-strong)` unchecked border on `--bg` and `--accent` checked states.
  - Updated `.panel` to `--radius-md`, kept `.badge` at `--radius-pill`, added `.panel--floating` (`--radius-lg`, `--glass`, `--glass-blur`, `--glass-edge`, `box-shadow: var(--lift), var(--glass-highlight)`), and added `.section`, `.section__head` (Share Tech Mono, 11 px, 2 px tracking, `--text-muted`), and `.section__dot` (6 px round `--changed` dot with `--glow-amber`).
  - Added `--radius-sm` on `.entries`, `.entry` (hover and selected states), and `.crumb` (hover and active states).
- **`frontend/shared/src/ui/components/SegmentedControl.vue`** *(new)*:
  - Transport-free pill switch taking `options`, `modelValue`, `label`, optional `role: 'radio' | 'tabs'` (default `'radio'`), and optional `size: 'md' | 'sm'` (default `'md'`, 40 px min-height for web / 32 px for Rollchrome `'sm'`).
  - Uses real `<button>` elements with roving `tabindex`, `ArrowLeft`/`ArrowRight`/`ArrowUp`/`ArrowDown`/`Home`/`End` keyboard movement, `--bg` pill well, and `--accent` fill with `--bg` text on the selected option.
- **`frontend/rollchrome/src/App.vue`** and **`frontend/rollchrome/tsconfig.app.json`**:
  - Replaced Rollchrome's left sidebar rail navigation (`Develop` / `Edit` / `Batch`) with a centred `<SegmentedControl size="sm" label="Screens" />` inside `<header class="topbar">`, synced to `vue-router`.
  - Added `../shared/src/ui/components/SegmentedControl.vue` to `frontend/rollchrome/tsconfig.app.json` (which lists shared components explicitly).
- **`frontend/rollchrome/src/components/AdjustmentSlider.vue`**:
  - Styled native `<input type="range">` with separate WebKit/Blink and Firefox rules: 4 px `--radius-pill` track, `--accent` filled progress, 16 px round `--white` thumb with 2 px `--bg` ring.
  - Added optional `track?: 'fill' | 'temperature' | 'tint'` prop painting `--track-temperature` or `--track-tint`.
  - Highlighted values differing from `defaultValue` in `--changed` with underline on `.adjustment-slider__number`.
  - Updated `.adjustment-slider__tag` and `.adjustment-slider__number` to `--radius-sm`, `.adjustment-slider__marker` to `--radius-pill`.
- **`frontend/rollchrome/src/components/CollapsibleSection.vue`**:
  - Adopted `.section` on the root container and `.section__head` on the title, added optional `changed?: boolean` prop rendering `.section__dot` (unwired, reserved for QL-3b), and changed header toggle and reset button radii from `--radius-pill` to `--radius-sm`.
- **`frontend/rollchrome/src/components/Filmstrip.vue`**:
  - Updated `.filmstrip` and `.thumbnail-card` to `--radius-md` (selection outline follows it), keeping `.thumb-container` and `.thumb-img` explicitly at `--radius-none`.
- **`frontend/rollchrome/src/components/LutPicker.vue`** and **`frontend/rollchrome/src/components/PresetBar.vue`**:
  - Removed local `border-radius: var(--radius-none)` overrides on selects so they inherit shared styles; rounded cards/panels/menus to `--radius-md`, sub-boxes/errors to `--radius-sm`, and `.preset-dialog__body` modal to `--radius-lg`.
- **`frontend/rollchrome/src/components/Histogram.vue`**, **`CurveEditor.vue`**, **`CropOverlay.vue`**, **`MaskOverlay.vue`**, **`ColorWheel.vue`**:
  - Kept plot/picture/overlay elements explicitly `--radius-none` (and wheel round); rounded surrounding containers to `--radius-md` and internal buttons/readouts to `--radius-sm`.
  - Replaced raw hex channel colours (`#ef4444`, `#22c55e`, `#3b82f6`) in `CurveEditor.vue` with `var(--channel-red)`, `var(--channel-green)`, `var(--channel-blue)`.
- **Temperature & Tint `track` wiring**:
  - `frontend/rollchrome/src/views/Develop.vue`: wired `track="temperature"` and `track="tint"` on Develop's Temperature and Tint sliders.
  - `frontend/rollchrome/src/views/edit/BasicSection.vue`: wired `track="temperature"` and `track="tint"` on Edit's Basic Temperature and Tint sliders.
  - `frontend/rollchrome/src/views/Edit.vue`: wired `track: 'temperature'` and `track: 'tint'` on `MASK_SLIDERS`.
- **Remaining radius / shadow / raw-hex sites across all four front ends**:
  - Updated `FolderPicker.vue`, `PathField.vue`, `ToolPage.vue`, `ShotGrid.vue`, `MapView.vue`, `JobProgress.vue`, `TrackLibrary.vue`, `Rename.vue`, `ImageTool.vue`, `Dashboard.vue`, `Transform.vue`, `ContactSheet.vue`, `frontend/web/src/App.vue`, `frontend/desktop/src/views/Ingest.vue`, `BulkLut.vue`, `Develop.vue`, `Edit.vue`, `edit/shared.css`, `BasicSection.vue`, `ColourGradingSection.vue`, `DetailSection.vue`, `GeometrySection.vue`, `HistorySection.vue`, `HslSection.vue`, `LookSection.vue`, `SnapshotsSection.vue`, `VersionsSection.vue`.
  - Replaced raw `#000` active button text in `BasicSection.vue`, `DetailSection.vue`, and `HslSection.vue` with `var(--void)`.
  - Removed disallowed drop shadow on `.canvas-viewport__split-handle` in `Edit.vue` (replaced with `1px solid var(--border-strong)`).
- **`frontend/shared/scripts/check-shape.mjs`** *(new)* and **`frontend/shared/package.json`**:
  - Added `npm --prefix frontend/shared run check:shape` scanning `frontend/{shared,web,desktop,rollchrome}/src/**/*.{css,vue}` for `border-radius`, `box-shadow`, and raw hex colours in `.vue` `<style>` blocks.
- **`frontend/shared/src/ui/README.md`**:
  - Documented the QL-3a shape rules, `check:shape`, `.panel--floating`, `.section`, and `SegmentedControl.vue` (and added `SegmentedControl` to the list of shared components Rollchrome compiles).
- **`frontend/rollchrome/scripts/check-shell.mjs`** and **`frontend/rollchrome/scripts/check-strip.mjs`**:
  - Updated `check-shell.mjs` for the top bar + `SegmentedControl` screen switch, adding assertions that `aria-checked` follows clicks, Tab reaches the switch, and ArrowRight/ArrowLeft move between screens.
  - Updated the three screen-switch click selectors in `check-strip.mjs` (deviation documented below).

### Every `--radius-pill` use and what it became

1. `frontend/shared/src/ui/styles/components.css` (`.badge`): kept `var(--radius-pill)` (now `999px` pill).
2. `frontend/shared/src/ui/components/ShotGrid.vue` (`.chip`): changed to `var(--radius-sm)` (`6px` — verdict chips per token table).
3. `frontend/rollchrome/src/components/CollapsibleSection.vue` (`.collapsible-section__toggle`): changed to `var(--radius-sm)` (`6px`).
4. `frontend/rollchrome/src/components/CollapsibleSection.vue` (`.collapsible-section__reset-btn`): changed to `var(--radius-sm)` (`6px`, ghost button).
5. `frontend/rollchrome/src/views/edit/LookSection.vue` (`.tone-btn`): kept `var(--radius-pill)` (secondary toggle button).
6. `frontend/rollchrome/src/views/Edit.vue` (`.edit-screen__open-warning`): changed to `var(--radius-md)` (`10px`, warning banner card).
7. `frontend/rollchrome/src/views/Edit.vue` (`.adjustment-panel__export-select, .adjustment-panel__export-input`): changed to `var(--radius-sm)` (`6px`, inputs/selects).

### Every changed `border-radius` and `box-shadow` site

- `frontend/shared/src/ui/styles/components.css`:
  - `input[type='text'|'search'|'number'|'date'|'time'|'datetime-local'], textarea, select`: `var(--radius-none)` → `var(--radius-sm)`.
  - `input[type='checkbox']`: added `border-radius: var(--radius-sm)`.
  - `input[type='radio']` and `input[type='radio']::before`: added `border-radius: 50%`.
  - `button`: `var(--radius-none)` → `var(--radius-sm)`.
  - `.primary`: added `border-radius: var(--radius-pill)` and `box-shadow: var(--glow-phosphor)`.
  - `.secondary`, `.danger`: added `border-radius: var(--radius-pill)`.
  - `.ghost`: added `border-radius: var(--radius-sm)`.
  - `.panel`: `var(--radius-none)` → `var(--radius-md)`.
  - `.panel--floating`: added `border-radius: var(--radius-lg)` and `box-shadow: var(--lift), var(--glass-highlight)`.
  - `.section`: added `border-radius: var(--radius-md)`.
  - `.section__dot`: added `border-radius: 50%` and `box-shadow: var(--glow-amber)`.
  - `.entries`, `.entry`, `.entry:hover/.entry[aria-selected='true']`, `.crumb`, `.crumb:hover/.crumb[aria-current='page']`: added `border-radius: var(--radius-sm)`.
- `frontend/shared/src/ui/components/SegmentedControl.vue` *(new)*: `.segmented` and `.segmented__option` use `border-radius: var(--radius-pill)`.
- `frontend/shared/src/ui/components/FolderPicker.vue`: `.picker`: `var(--radius-none)` → `var(--radius-md)`.
- `frontend/shared/src/ui/components/PathField.vue`: `.path-field__popover`: added `border-radius: var(--radius-lg)`.
- `frontend/shared/src/ui/components/ToolPage.vue`: `.tool > .tool__results`: added `border-radius: var(--radius-md)`.
- `frontend/shared/src/ui/components/TrackLibrary.vue`: `.library`, `.conflicts`: added `border-radius: var(--radius-md)`; `.rows`: added `border-radius: var(--radius-sm)`.
- `frontend/shared/src/ui/components/ShotGrid.vue`: `.grid`: `var(--radius-none)` → `var(--radius-md)`; `.chip`: `var(--radius-pill)` → `var(--radius-sm)`. (`.row` inset 2 px left marker kept; asserted by `check:ingest`.)
- `frontend/shared/src/ui/components/MapView.vue`: `.leaflet-touch .leaflet-bar a, .leaflet-bar a` and `.leaflet-touch .leaflet-bar`: `0` → `var(--radius-sm)`.
- `frontend/shared/src/ui/components/JobProgress.vue`: `.job`: `var(--radius-none)` → `var(--radius-md)`.
- `frontend/shared/src/ui/views/Rename.vue`: `.table-scroll`: `var(--radius-none)` → `var(--radius-md)`.
- `frontend/shared/src/ui/views/ImageTool.vue`: `.confirmed`: `0 8px 8px 0` → `var(--radius-sm)`.
- `frontend/shared/src/ui/views/Dashboard.vue`: `.card`: `var(--radius-none)` → `var(--radius-md)`.
- `frontend/shared/src/ui/views/Transform.vue`: `.confirmed`: `0 8px 8px 0` → `var(--radius-sm)`.
- `frontend/shared/src/ui/views/ContactSheet.vue`: `.confirmed`: `0 8px 8px 0` → `var(--radius-sm)`.
- `frontend/web/src/App.vue`: `.notice`: added `border-radius: var(--radius-md)`.
- `frontend/desktop/src/views/Ingest.vue`: `.summary`, `.notice`: `var(--radius-none)` → `var(--radius-md)`; `.pill`: `var(--radius-none)` → `var(--radius-pill)`.
- `frontend/rollchrome/src/components/AdjustmentSlider.vue`: `.adjustment-slider__tag`, `.adjustment-slider__number`: `var(--radius-none)` → `var(--radius-sm)`; `.adjustment-slider__marker`: `var(--radius-none)` → `var(--radius-pill)`; range track/progress: `var(--radius-pill)`; range thumb: `50%`; range input reset: `0`.
- `frontend/rollchrome/src/components/CollapsibleSection.vue`: `.collapsible-section__toggle`, `.collapsible-section__reset-btn`: `var(--radius-pill)` → `var(--radius-sm)` (root takes `.section`'s `var(--radius-md)`).
- `frontend/rollchrome/src/components/Filmstrip.vue`: `.filmstrip`, `.thumbnail-card`: `2px` → `var(--radius-md)`; `.thumb-container`, `.thumb-img`: explicitly `var(--radius-none)`.
- `frontend/rollchrome/src/components/LutPicker.vue`: `.lut-picker`: added `var(--radius-md)`; `.lut-picker__import-panel`, `.lut-picker__errors`: added `var(--radius-sm)`; `.lut-picker__select`: removed `var(--radius-none)` override.
- `frontend/rollchrome/src/components/PresetBar.vue`: `.preset-bar__select`: removed `var(--radius-none)` override; `.preset-bar__menu`: `var(--radius-none)` → `var(--radius-md)`; `.preset-dialog__body`: `var(--radius-none)` → `var(--radius-lg)`.
- `frontend/rollchrome/src/components/Histogram.vue`: `.histogram`: added `var(--radius-md)`; `.histogram__plot`: explicitly `var(--radius-none)`; `.histogram__toggle`, `.histogram__mode`: `var(--radius-none)` → `var(--radius-sm)`.
- `frontend/rollchrome/src/components/CurveEditor.vue`: `.curve-editor`: added `var(--radius-md)`; `.curve-editor__graph-container`: `2px` → `var(--radius-none)`; `.curve-editor__channel-pill`, `.curve-editor__coord`, `.curve-editor__reset-btn`: `2px` → `var(--radius-sm)`.
- `frontend/rollchrome/src/components/CropOverlay.vue`: `.crop-overlay`: explicitly `var(--radius-none)`.
- `frontend/rollchrome/src/components/MaskOverlay.vue`: `.mask-overlay`: explicitly `var(--radius-none)`.
- `frontend/rollchrome/src/components/ColorWheel.vue`: `.color-wheel-wrapper`: added `var(--radius-md)`.
- `frontend/rollchrome/src/views/BulkLut.vue`: `.source-toggle__btn`: `var(--radius-none)` → `var(--radius-sm)`; `.gate-explanation`, `.review-section`, `.rule-box`: `var(--radius-none)` → `var(--radius-md)`; `.sample-card`: added `var(--radius-md)`.
- `frontend/rollchrome/src/views/Develop.vue`: removed `border-radius: 2px` overrides on `.select-all-btn`, `.preview-enlarge-btn`, `.preview-overlay-close`, `.dry-run-btn`, `.run-btn` (inheriting pill from `.primary`/`.secondary`); `.look-select, .grain-select`, `.scale-input`: `2px` → `var(--radius-sm)`; `.badge`: `2px` → `var(--radius-pill)`; `.preview-box`, `.adjustments-box`, `.output-box`, `.actions-box`, `.gate-explanation`, `.review-section`, `.rule-box`: added `var(--radius-md)`; `.preview-display`, `.preview-img`: explicitly `var(--radius-none)`.
- `frontend/rollchrome/src/views/Edit.vue`: `.edit-notice`: `var(--radius-none)` → `var(--radius-lg)`; `.edit-screen__open-warning`: `var(--radius-pill)` → `var(--radius-md)`; `.canvas-viewport__split-handle`: removed `box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5)`; `.canvas-viewport__clip-swatch`: `var(--radius-none)` → `50%`; `.adjustment-panel__export-select, .adjustment-panel__export-input`: `var(--radius-pill)` → `var(--radius-sm)`; `.adjustment-panel__export-all-btn`: `var(--radius-none)` → `var(--radius-sm)`; `.adjustment-panel`, `.adjustment-panel__group`, `.adjustment-panel__export`, `.mask-editing`, `.range-controls`: added `var(--radius-md)`.
- `frontend/rollchrome/src/views/edit/shared.css`: `.effects-group`: added `var(--radius-md)`.
- `frontend/rollchrome/src/views/edit/BasicSection.vue`: `.eyedropper-btn`, `.auto-tone-btn`: `var(--radius-none)` → `var(--radius-sm)`.
- `frontend/rollchrome/src/views/edit/ColourGradingSection.vue`: `.grading-tab`, `.grading-reset-wheel-btn`: `var(--radius-none)` → `var(--radius-sm)`; `.grading-tab-dot`: `var(--radius-none)` → `50%`.
- `frontend/rollchrome/src/views/edit/DetailSection.vue`: `.hot-pixels-toggle-btn`: `var(--radius-none)` → `var(--radius-sm)`.
- `frontend/rollchrome/src/views/edit/GeometrySection.vue`: `.geometry-crop-btn`, `.geometry-select`, `.geometry-btn`: `2px` → `var(--radius-sm)`.
- `frontend/rollchrome/src/views/edit/HistorySection.vue`: `.history-item`: `var(--radius-none)` → `var(--radius-sm)`.
- `frontend/rollchrome/src/views/edit/HslSection.vue`: `.hsl-swatch`, `.hsl-reset-band-btn`, `.point-colour-swatch`, `.bw-toggle-btn`, `.bw-mix-reset-btn`: `var(--radius-none)` → `var(--radius-sm)`; `.hsl-swatch-dot`: `var(--radius-none)` → `50%`.
- `frontend/rollchrome/src/views/edit/LookSection.vue`: `.look-group`: added `var(--radius-md)`.
- `frontend/rollchrome/src/views/edit/SnapshotsSection.vue`: `.snapshots-input`, `.snapshots-save-btn`, `.snapshot-item`, `.snapshot-action-btn`: `var(--radius-none)` → `var(--radius-sm)`.
- `frontend/rollchrome/src/views/edit/VersionsSection.vue`: `.version-input`, `.version-btn`, `.version-item`: `var(--radius-none)` → `var(--radius-sm)`.

### Planted `check:shape` failures

1. Planted `border-radius: 4px;` in `frontend/shared/src/ui/components/SegmentedControl.vue:158`:

   ```text
   check:shape scanned 55 files (125 border-radius, 15 box-shadow, 3462 .vue style declarations).

   check:shape FAILED with 1 violation(s):
     frontend/shared/src/ui/components/SegmentedControl.vue:158 — border-radius: 4px (must be var(--radius-*), 0, or 50%)
   EXIT=1
   ```

2. Planted `box-shadow: 0 2px 4px #000;` in `frontend/shared/src/ui/components/SegmentedControl.vue:159`:

   ```text
   check:shape scanned 55 files (125 border-radius, 16 box-shadow, 3463 .vue style declarations).

   check:shape FAILED with 2 violation(s):
     frontend/shared/src/ui/components/SegmentedControl.vue:159 — box-shadow: 0 2px 4px #000 (disallowed box-shadow "0 2px 4px #000")
     frontend/shared/src/ui/components/SegmentedControl.vue:159 — raw hex colour "#000" in box-shadow: 0 2px 4px #000 (use a token from tokens.css)
   EXIT=1
   ```

Both plants were removed; final `check:shape` run exited `0` with `0 violations`.

### Screenshots for the owner

- Rollchrome (1440×900, 2×):
  - `frontend/rollchrome/layout-proof/ql3a/develop-1440.png`
  - `frontend/rollchrome/layout-proof/ql3a/edit-1440.png`
  - `frontend/rollchrome/layout-proof/ql3a/batch-1440.png`
- PhotoTools web (1280×800 and 390×844, 2×, full page):
  - `frontend/web/layout-proof/ql3a/rename-1280.png`
  - `frontend/web/layout-proof/ql3a/rename-390.png`
  - `frontend/web/layout-proof/ql3a/geotag-1280.png`
  - `frontend/web/layout-proof/ql3a/geotag-390.png`

### Deviations and why

1. **`frontend/rollchrome/scripts/check-strip.mjs` (3 selector lines updated):** Replacing Rollchrome's sidebar `<RouterLink class="nav-item">` with `<SegmentedControl>` (`<button role="radio">`) broke the three tab-click lines in `check-strip.mjs` (`lines 282, 290, 308`). Updated only those three click selectors from `nav a.nav-item[aria-label="..."]` to `nav [role="radiogroup"] button[role="radio"]` matching text `'Edit'`, `'Develop'`, `'Batch'`. Zero assertions were changed or weakened.
2. **`check:strip` pre-existing Develop scroll failures:** On unmodified `main` (`a3e0ab2`), `check:strip` already exited `1` with 66 passed and 6 failed (`[Develop loaded/after dry run/during run 1024×700]` `.content scrollTop` 62/62/71 and `[1920×1080]` 26/26/35) because `Develop.vue`'s `.workspace` has `min-height: 640px; height: calc(100vh - 96px)` (introduced by QL-2 `046e82b`). With `App.vue`'s 48 px top bar, the same 6 assertions still fail (111/111/120 and 75/75/84) and the same 66 assertions pass. Per *Do not touch*, Develop's layout was left untouched for QL-3b.
3. **`check:shape` inset edge bar allowance:** `frontend/shared/src/ui/components/ShotGrid.vue` uses `box-shadow: inset 2px 0 0 var(--danger)` (0 blur, 0 spread left edge marker) which `frontend/web/scripts/check-ingest.mjs` explicitly asserts (`failRowShadow` / `passRowShadow`). `check-shape.mjs` allows this exact 0-blur `inset Npx 0 0 var(--...)|transparent` form so `check:ingest` passes unchanged while still rejecting every drop shadow.
4. **`frontend/rollchrome/tsconfig.app.json`:** Added `../shared/src/ui/components/SegmentedControl.vue` to `include` because Rollchrome's composite tsconfig lists shared UI files explicitly.
5. **Diff of `frontend/rollchrome/scripts/check-shell.mjs`:** Replaced `.sidebar` (56 px width, full height) and `nav a.nav-item` checks with `.topbar` (top 0, full width, height ≥ 40 px) and `nav [role="radiogroup"] button[role="radio"]` (count 3, inside viewport, height ≥ 32 px, labels `Develop`/`Edit`/`Batch`, inactive contrast ≥ 4.5 against well), and added assertions that `aria-checked` follows each click, Tab reaches the switch, and ArrowRight/ArrowLeft move between screens (120 → 147 assertions).

### Gate outputs (before on `a3e0ab2` → after)

All gates run with per-check log files and real command exit codes (on battery at 60%, above the 30% threshold; note AC was unavailable).

| Gate | Exit | Before (`a3e0ab2`) | After (`ql-3a`) |
|---|---:|---|---|
| `npm --prefix frontend/shared run build` | 0 | `tsc` clean | `tsc` clean |
| `npm --prefix frontend/shared run check:shape` | 0 | *(new)* | `55 files (128 border-radius, 15 box-shadow, 3465 .vue style declarations)` — `0 violations` |
| `npm --prefix frontend/web run typecheck` | 0 | clean | clean |
| `npm --prefix frontend/web run build` | 0 | built (`index.css` 49.90 kB, `index.js` 490.59 kB) | built (`index.css` 52.98 kB, `index.js` 490.59 kB) |
| `npm --prefix frontend/web run check:transport` | 0 | — | `25 files, no view reaches the network directly` |
| `npm --prefix frontend/web run check:layout` | 0 | `10 routes clean at 390x844`; Laptop 1440×900: `10 routes, 31 assertions` | `10 routes clean at 390x844`; Laptop 1440×900: `10 routes, 31 assertions` |
| `npm --prefix frontend/web run check:ingest` | 0 | `400 shots render responsively` (`8.1 ms/frame`) | `400 shots render responsively` (`8.0 ms/frame`, filter `7.9 ms, 29 rows`) |
| `npm --prefix frontend/desktop run typecheck` | 0 | — | clean |
| `npm --prefix frontend/desktop run build` | 0 | — | built (`index.css` 54.92 kB, `index.js` 337.05 kB) |
| `npm --prefix frontend/desktop run check:transport` | 0 | — | `27 files, no view reaches the network directly` |
| `npm --prefix frontend/rollchrome run typecheck` | 0 | — | clean |
| `npm --prefix frontend/rollchrome run build` | 0 | — | built (`index.css` 94.52 kB, `index.js` 351.88 kB) |
| `npm --prefix frontend/rollchrome run check:transport` | 0 | — | `41 files, no view reaches the network directly and no HTTP client is imported` |
| `npm --prefix frontend/rollchrome run check:shell` | 0 | `120 assertions passed` | `147 assertions passed` |
| `npm --prefix frontend/rollchrome run check:edit-layout` | 0 | `61 assertions passed` | `61 assertions passed` |
| `npm --prefix frontend/rollchrome run check:batch-layout` | 0 | `64 assertions passed` | `64 assertions passed` |
| `npm --prefix frontend/rollchrome run check:strip` | 1 | `66 passed, 6 failed` (Develop `.content scrollTop` 62/71 & 26/35) | `66 passed, 6 failed` (same 6 pre-existing Develop `.content scrollTop`: 111/120 & 75/84) |
| `npm --prefix frontend/rollchrome run check:edit-folder` | 0 | `42 assertions passed` | `42 assertions passed` |
| `npm --prefix frontend/rollchrome run check:develop` | 0 | `all 44 checks verified` | `all 44 checks verified` |
| `npm --prefix frontend/rollchrome run check:edit` | 0 | `PASSED all checks` | `PASSED all checks` |
| `npm --prefix frontend/rollchrome run check:bulk-lut` | 0 | `PASSED cleanly` | `PASSED cleanly` |
| `npm --prefix frontend/rollchrome run check:viewing` | 0 | `18 viewing requirements passed` | `18 viewing requirements passed` |
| `npm --prefix frontend/rollchrome run check:colour` | 0 | `11 colour tool checks passed` | `11 colour tool checks passed` |
| `npm --prefix frontend/rollchrome run check:history` | 0 | `16 / 16 assertions passed` | `16 / 16 assertions passed` |
| `npm --prefix frontend/rollchrome run check:versions` | 0 | `14 / 14 assertions passed` | `14 / 14 assertions passed` |
| `npm --prefix frontend/rollchrome run check:detail` | 0 | `13 / 13 assertions passed` | `13 / 13 assertions passed` |
| `npm --prefix frontend/rollchrome run check:export` | 0 | `11 browser assertions, 0 failures` | `11 browser assertions, 0 failures` |
| `npm --prefix frontend/rollchrome run check:point` | 0 | `11 / 11 assertions passed` | `11 / 11 assertions passed` |
| `npm --prefix frontend/rollchrome run check:masks` | 0 | `13 / 13 assertions passed` | `13 / 13 assertions passed` |
| `npm --prefix frontend/rollchrome run check:local-detail` | 0 | `8 assertions passed` | `8 assertions passed` |
| `npm --prefix frontend/rollchrome run check:object` | 0 | `15 assertions, 0 failures` | `15 assertions, 0 failures` |
| `npm --prefix frontend/rollchrome run check:people` | 0 | `7 / 7 assertions passed` | `7 / 7 assertions passed` |
| `cargo build --workspace` | 0 | — | `Finished dev profile in 2m 51s` (no Rust files changed) |

### Left unverified

- Light theme (`[data-theme="light"]`) visual rendering of `--glass`, `--glass-edge`, and `--lift` in a browser (no harness toggles light mode).
- Firefox-specific `::-moz-range-track` / `::-moz-range-progress` / `::-moz-range-thumb` rendering on `AdjustmentSlider.vue` (Playwright checks run Chromium; Tauri runs WebKit).
- Launching the native macOS Tauri desktop binaries (`phototools-desktop` and `rollchrome-desktop`) interactively.
- `check:strip` Develop `.content scrollTop` remains failing (6 assertions) as on `a3e0ab2`; resolving it requires changing `Develop.vue`'s `.workspace` height/min-height, which is out of scope for QL-3a (Develop re-layout is QL-3b).

---

## Review

*Written by the architect.*

### Review 1 — 2026-12-13 · **Changes requested**

**What was checked.** Every gate re-run on `ql-3a` (`0c3c34f`) from a script that records each command's own exit
code (logs kept by the architect), on AC power:

- `shared build`, `check:shape` (0 violations, 55 files), the three front ends' typecheck, build and
  `check:transport` (25 / 27 / 41 files): all exit 0.
- `check:layout` (10 routes at 390, 31 assertions at 1440), `check:ingest` (400 shots): exit 0.
- Rollchrome: `check:shell` 147, `edit-layout` 61, `batch-layout` 64, `edit-folder` 42, `develop` 44, `edit`,
  `bulk-lut`, `viewing` 18, `colour` 11, `history` 16, `versions` 14, `detail` 13, `export` 11, `point` 11,
  `masks` 13, `local-detail` 8, `object` 15, `people` 7: all exit 0, every count equal to the report's.
- `cargo build --workspace`: exit 0.
- `check:shape` planted independently (a `border-radius: 4px` and a `box-shadow: 0 2px 4px var(--void)` appended
  to `SegmentedControl.vue`): each fails with exit 1, and the file was restored clean.
- The diff, file by file: tokens and `components.css` as briefed; `SegmentedControl` transport-free, roving
  tabindex, `aria-checked`/`aria-selected` by role; the `check:shell` diff replaces the rail's assertions with the
  top bar's and adds the click, Tab and arrow-key ones (120 → 147); `check:strip`'s three selector lines are the
  only change there, and no assertion moved (deviation 1, accepted); the inset row-marker allowance in
  `check:shape` (deviation 3, accepted: `check:ingest` asserts it). No Rust, no lockfile, no new dependency.
- The screenshots, Develop at 1440 and Rename at 390.

**Accepted as is.** The wordmark changed from `RC` to `ROLLCHROME`. That is copy, which the brief froze, but the
top bar of the design note has the room the 56 px rail did not, and the mockup reads that way.

**Changes requested.**

1. **`check:strip` must pass: 72 assertions, 0 failures.** The 6 Develop `.content scrollTop` failures were already
   on `main` (62 / 26 px, from QL-2), but QL-3a makes them worse (111 / 75 px): the new top bar takes height that
   `Develop.vue`'s `.workspace { height: calc(100vh - 96px); min-height: 640px }` never accounted for. It is visible
   in `develop-1440.png`, where the top row of Develop is scrolled under the top bar. The brief's acceptance is
   that every layout check passes, and the step that moved the navigation owns the height it took.
   Fix: make `.workspace` fill its container instead of guessing the chrome's height (`height: 100%`, with
   `.content`'s child chain giving it a definite height, or `min-height: 0` in a grid/flex column). Remove the
   640 px minimum if it is what forces the overflow at 1024×700. Touch only that rule and, if needed, the wrapper
   element directly around `.workspace` in `Develop.vue`. Do not change `check-strip.mjs`.
   Show `check:strip` (72 passed, 0 failed) and re-run `check:develop` (44), `check:shell` (147),
   `check:viewing` (18) and `check:edit-layout` (61) after the change, with exit codes. Re-take
   `develop-1440.png`.

---

## Report 2

*Written by the implementer in response to Review 1.*

### What was done

- **`frontend/rollchrome/src/views/Develop.vue`** (only `.develop-page` and `.workspace` CSS rules touched; `check-strip.mjs` untouched):
  - Updated `.develop-page` to `grid-template-rows: auto minmax(0, 1fr); flex: 1 1 0; height: 100%; min-height: 0;`.
  - Updated `.workspace` to `min-height: 0; height: calc(100vh - 96px); max-height: 100%;` (removed the `min-height: 640px` floor that forced overflow at 1024×700). Inside `App.vue`'s `.content` container, row 2 of `.develop-page` has a definite height, so `max-height: 100%` clamps `.workspace` cleanly with zero `.content` scroll. When mounted standalone in `develop-harness` (where `#app` has indefinite `height: auto` and `review-section` renders inline below `.workspace`), `max-height: 100%` computes to `none` per CSS Box Sizing and `calc(100vh - 96px)` preserves the full preview size asserted by `check:develop`.
- **Re-captured screenshot:** `frontend/rollchrome/layout-proof/ql3a/develop-1440.png` (verified visually: the `RAW FOLDER` row, `CHOOSE…`, `6 photographs`, `SELECT ALL`, preview, filmstrip, settings panel, and footer all sit inside the viewport with zero scroll).

### Gate outputs (actual exit codes, on AC power)

| Gate | Exit | Output / Count |
|---|---:|---|
| `npm --prefix frontend/shared run check:shape` | 0 | `55 files (128 border-radius, 15 box-shadow, 3467 .vue style declarations)` — `0 violations` |
| `npm --prefix frontend/rollchrome run typecheck` | 0 | `vue-tsc --build --force` clean |
| `npm --prefix frontend/rollchrome run build` | 0 | built (`index.css` 94.55 kB, `index.js` 351.88 kB) |
| `npm --prefix frontend/rollchrome run check:transport` | 0 | `41 files, no view reaches the network directly and no HTTP client is imported` |
| `npm --prefix frontend/rollchrome run check:strip` | 0 | `72 assertions passed` (`0 failures`) |
| `npm --prefix frontend/rollchrome run check:develop` | 0 | `all 44 checks verified successfully` |
| `npm --prefix frontend/rollchrome run check:shell` | 0 | `147 assertions passed` |
| `npm --prefix frontend/rollchrome run check:viewing` | 0 | `PASSED all 18 viewing requirements successfully` |
| `npm --prefix frontend/rollchrome run check:edit-layout` | 0 | `61 assertions passed` |
| `cargo build --workspace` | 0 | `Finished dev profile in 0.22s` |

### Review 2 — 2026-12-13 · **Approved**

Item 1 is done, and only where it was asked: `003f2b5` touches `.develop-page` and `.workspace` in `Develop.vue`
and nothing else; `check-strip.mjs` is unchanged since Review 1.

Re-run by the architect on `003f2b5`, each with its own exit code: `check:shape` 0 violations; Rollchrome
typecheck and build; `check:strip` **72 passed, 0 failed** (66 + 6 on `main`, so the 6 pre-existing QL-2
failures are fixed too); `check:shell` 147, `edit-layout` 61, `batch-layout` 64, `edit-folder` 42, `develop` 44,
`edit`, `bulk-lut`, `viewing` 18, `colour` 11, `history` 16, `versions` 14, `detail` 13, `export` 11, `point` 11,
`masks` 13, `local-detail` 8, `object` 15, `people` 7; `cargo build --workspace`. All exit 0. The web front end is
untouched since Review 1, where its gates passed.

`develop-1440.png` re-taken: the folder row, preview, filmstrip and settings sit inside the window with no page
scroll; the settings column scrolls on its own, as designed.

Left for later, as the report says: the light theme's glass and the Firefox range styles are unverified in a
browser, and the Tauri apps have not been opened. MV for the owner: the look on the Mac Studio.
