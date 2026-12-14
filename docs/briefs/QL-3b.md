# `QL-3b` · Develop re-laid: a floating inspector in three tabs

> **Status:** briefed
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-3b` · **Branch:** `ql-3b`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules**, **Gates**, and **The design language** (rewritten by QL-3a: the radius scale, the one
  shadow `--lift` for `.panel--floating` only, `check:shape`).
- `docs/rollchrome/ql-3-design-note.md`, section **Develop, re-laid**, and **The owner's decisions** at the end.
- `docs/briefs/QL-3a.md`, the step before this one: what it added (`SegmentedControl`, `.panel--floating`,
  `.section` / `.section__head` / `.section__dot`, `CollapsibleSection`'s unwired `changed` prop,
  `AdjustmentSlider`'s `track` prop) and how its gates were run.
- `frontend/rollchrome/src/views/Develop.vue` (all of it), `frontend/rollchrome/src/developState.ts`,
  `frontend/rollchrome/src/components/CollapsibleSection.vue`, `frontend/shared/src/ui/components/SegmentedControl.vue`.
- `frontend/rollchrome/scripts/check-develop.mjs` and its harness `frontend/rollchrome/scripts/develop-harness/`.

### Goal

Develop's settings are one long column today: every control the same weight, the film look, the light controls,
the detail controls and the output settings stacked so the bottom ones are a scroll away. The owner chose the QL-3
mockup (2026-12-02): **the settings become a floating glass inspector with three tabs, Look · Light · Output**,
grouped into sections that mark what has been changed, with Dry run and Develop always visible beneath it. The
photograph gets the stage to itself.

This is a **re-layout**. No control is added or removed, none changes what it does, and no data the front end does
not already have is shown. Where the design note asks for data that does not exist yet (see **Not in this step**),
leave it out.

### Change

All in `frontend/rollchrome/src/views/Develop.vue` unless another file is named.

**1. The inspector (`aside.controls-panel`).**

- It becomes a floating card: add the shared class `panel--floating` (glass, `--radius-lg`, `--lift`), inset
  12 px (`--space-3`) from the window's right edge, top and bottom of the workspace, 360 px wide as today
  (`--settings-width`).
- Inside it, top to bottom:
  1. a `SegmentedControl` with `role="tabs"`, `size="sm"`, `label="Settings"`, options **Look**, **Light**,
     **Output** (values `look`, `light`, `output`);
  2. the active tab's panel, which **scrolls inside itself** (`overflow-y: auto; min-height: 0`);
  3. the footer, unchanged in content (see 5).
- Tab panels: each a `role="tabpanel"` element with `aria-labelledby` pointing at its tab button. Hidden panels use
  **`v-show`, not `v-if`**, so their state (open sections, focused inputs, the slider values' local state) survives
  a tab switch and no request is re-sent.
  `SegmentedControl` does not give its buttons ids today. Add an optional prop `idPrefix?: string` to it: when given,
  each button gets `id="${idPrefix}-${option.value}"` and, in `tabs` mode, `aria-controls="${idPrefix}-${option.value}-panel"`.
  That is the only change to the shared component; nothing else uses the prop yet.
- The active tab is kept in `developState.ts` as `moduleInspectorTab = ref<'look' | 'light' | 'output'>('look')`,
  beside the other `module*` refs, so going to Edit and back keeps it. It is not saved to disk.

**2. The Look tab**, in this order:

1. **The film card**: a `.section` card at the top showing the look that applies to the photograph on the stage
   (`lastClicked`, as the preview does today):
   - the look's **name** in Share Tech Mono at 18 px, `--text-heading`;
   - beneath it, in `--text-muted` at 13 px: the **maker**, and for a film look its **group** in words
     (`colour_negative` → "Colour negative", `slide` → "Slide", `motion_picture` → "Motion picture",
     `black_and_white` → "Black and white"), joined by ` · `;
   - for a tungsten stock, a third line: "Tungsten · blue in daylight" when the 85B filter is off, "Tungsten ·
     85B filter on" when it is on;
   - the existing film credit line (`data-testid="film-credit"`) moves into the card, unchanged;
   - when the selection holds more than one look, the card says "Mixed looks" and nothing else.
   - `data-testid="film-card"`. All of this comes from `BuiltinLookInfo` (`name`, `maker`, `group`, `tungsten`) and
     the state Develop already has. No swatch: there is no swatch data (see **Not in this step**).
2. The **Film look** picker (`data-testid="look-select"`), as today, grouped as today.
3. **Grain**, as today (shown only when every selected photograph has a film look).
4. The **85B filter** switch, as today (only for tungsten stocks).
5. The **Save as LUT** row (`lutStock`), as today.

**3. The Light tab**, four sections, each a `CollapsibleSection` (all open by default) with its head in capitals
and its `changed` prop wired:

| Section | Controls | `changed` is true when |
|---|---|---|
| **EXPOSURE** | Exposure | exposure ≠ 0 |
| **WHITE BALANCE** | Temperature, Tint (with their QL-3a tracks and the as-shot marker, as today) | either differs from its default |
| **TONE** | Contrast, Highlights, Shadows | any differs from 0 |
| **DETAIL** | Noise reduction, Capture sharpening, Lens correction | any differs from its default (the Apple defaults when the Apple neutral is selected, as the sliders' `default-value` already computes; lens correction's default is on) |

"Differs" is judged on the **selection** as the sliders show it; a mixed value counts as changed. Compute each in
one `computed` per section, not inline in the template. Pass **`:show-reset="false"`**: the component shows a Reset
button by default, and a per-section reset would be a new control (G11). The existing `data-testid="light-group"`
wrapper goes; give the four sections the component's `test-id` prop `section-exposure`, `section-white-balance`,
`section-tone`, `section-detail` (check how `CollapsibleSection` renders `testId` and use what it renders in the
checks), and keep every slider's own `test-id` / `data-testid` exactly as it is.

**4. The Output tab**: format, quality, long edge and the destination note, as today, in one `.section` headed
**OUTPUT**. Nothing in it changes behaviour.

**5. The footer** (`footer.actions-box.controls-footer`) stays where UI-5 put it, at the bottom of the inspector,
outside the scrolling panel, visible whichever tab is active. It keeps the **scope** switch (All photographs /
Selected only), Dry run and Develop. The design note lists scope under Output; it stays in the footer because it
decides what the Develop button acts on, so it must be in view when that button is pressed. Develop is the
`.primary` pill; Dry run is `.secondary`.

**6. The stage.**

- The preview loses its panel border and background: the photograph sits on `--void`. Keep the file name and
  Enlarge above it, as today.
- **Crop marks**: four 14 px L-shaped corner marks at the corners of the displayed image, 1 px, `--text-muted`,
  drawn with pseudo-elements or four absolutely positioned spans inside the element that sizes to the image. They
  are decoration: `aria-hidden="true"`, `pointer-events: none`.
- The filmstrip below keeps QL-3a's `--radius-md` ring.

**7. Develop's folder row** (`header.top-bar`) stays where it is, inside Develop. The design note puts the folder
in the application's top bar; that would put Develop's state in `App.vue`, which this step does not touch.

### Do not touch

- `App.vue`, Edit, Batch, any other view; the shared styles (`tokens.css`, `components.css`, `base.css`).
- `SegmentedControl.vue` except the `idPrefix` prop above.
- `api.ts`, Rust, any command: no new data.
- What any control does, its range, its default, its label text, or the request it sends.
- The status strip and its drawer (UI-6): the review summary and the job progress stay there.

### Not in this step

These are in the design note but need data the front end does not have. Leave them out and do not stub them; the
architect raises them with the owner:

- the histogram at the top of the inspector;
- the EXIF line above the photograph (camera · ISO · shutter · focal length);
- the film card's ISO, swatch and "printed on".

### Acceptance

- [ ] **`check:develop` passes with every existing assertion kept**, and grows by the new ones below. The only edits
  allowed to existing steps are a tab click inserted before a step that uses a control on another tab (for example
  `await page.getByRole('tab', { name: 'Light' }).click()` before the noise slider). Show the diff of
  `check-develop.mjs` in the report and the count before (44) and after.
- [ ] New assertions in `check-develop.mjs`:
  - the tab list has three tabs, Look · Light · Output; `aria-selected` follows a click; ArrowRight moves to the
    next tab and shows its panel;
  - with each tab active, its panel is visible and the other two are not (`toBeHidden` equivalent);
  - with each tab active, at 1024×700 and at 1920×1080, Dry run and Develop are fully inside the viewport and the
    page does not scroll (`.content` `scrollTop` 0, `document.scrollingElement.scrollHeight <= innerHeight`);
  - the film card shows the selected look's name; for a tungsten stock it shows "Tungsten · blue in daylight", and
    "Tungsten · 85B filter on" after the 85B switch is turned on;
  - `section-white-balance`'s dot is absent at defaults, present after moving Temperature, and absent again after
    resetting it; the same for `section-tone` with Contrast;
  - the tab survives a trip to Edit and back.
- [ ] **Every other check passes unchanged**: `check:shell` 147, `check:strip` 72, `check:viewing` 18,
  `check:edit-layout` 61, `check:batch-layout` 64, `check:edit-folder` 42, and the rest of Rollchrome's list in
  `CLAUDE.md`. If `check:strip` or `check:viewing` reaches a Develop control on a hidden tab, the same tab-click rule
  applies and the diff is shown.
- [ ] `check:shape`: 0 violations. No raw hex in `Develop.vue`.
- [ ] **Screenshots for the owner** in `frontend/rollchrome/layout-proof/ql3b/`: Develop at 1440×900 with each tab
  active (`develop-look.png`, `develop-light.png`, `develop-output.png`), and Light with a changed value showing a
  dot (`develop-light-changed.png`). Name them in the report.

### Gates

Record each command's **own** exit code: write each command's output to a file and take `$?` from the command
itself, never from a pipe into `tail` or `grep`.

```sh
npm --prefix frontend/shared run build
npm --prefix frontend/shared run check:shape
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
# every Rollchrome browser check in CLAUDE.md's Gates list, check:develop first
npm --prefix frontend/web run typecheck        # SegmentedControl is shared
npm --prefix frontend/desktop run typecheck
cargo build --workspace                        # the desktop app embeds the built front end
```

This is a fresh worktree: run `npm install` in `frontend/shared`, `frontend/web`, `frontend/desktop` and
`frontend/rollchrome` first, and **restore any lockfile `npm install` changes** (`git checkout -- '*package-lock.json'`);
this step adds no dependency.

**Battery and compute:** before a run longer than a minute, `pmset -g batt | head -1`. On battery below 30%, stop
and ask. Run the browser checks on AC if you can.

### Report back

In **Report** below:

- what you did, by file;
- the `check-develop.mjs` diff and its count before and after; any other check's diff;
- every gate's actual output and exit code;
- the screenshots' paths;
- anything you could not verify.

Do not tick the acceptance boxes; the review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect.*
