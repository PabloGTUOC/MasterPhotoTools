# `QL-3b` · Develop re-laid: a floating inspector in three tabs

> **Status:** approved 2026-12-14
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

- [x] **`check:develop` passes with every existing assertion kept**, and grows by the new ones below. The only edits
  allowed to existing steps are a tab click inserted before a step that uses a control on another tab (for example
  `await page.getByRole('tab', { name: 'Light' }).click()` before the noise slider). Show the diff of
  `check-develop.mjs` in the report and the count before (44) and after.
- [x] New assertions in `check-develop.mjs`:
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
- [x] **Every other check passes unchanged**: `check:shell` 147, `check:strip` 72, `check:viewing` 18,
  `check:edit-layout` 61, `check:batch-layout` 64, `check:edit-folder` 42, and the rest of Rollchrome's list in
  `CLAUDE.md`. If `check:strip` or `check:viewing` reaches a Develop control on a hidden tab, the same tab-click rule
  applies and the diff is shown.
- [x] `check:shape`: 0 violations. No raw hex in `Develop.vue`.
- [x] **Screenshots for the owner** in `frontend/rollchrome/layout-proof/ql3b/`: Develop at 1440×900 with each tab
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

### What was done, file by file

- **`frontend/shared/src/ui/components/SegmentedControl.vue`**:
  - Added optional `idPrefix?: string` prop. When provided, each option `<button>` gets `id="${idPrefix}-${option.value}"` and, in `tabs` mode, `aria-controls="${idPrefix}-${option.value}-panel"`. No other changes.
- **`frontend/rollchrome/src/developState.ts`**:
  - Added `moduleInspectorTab = ref<'look' | 'light' | 'output'>('look')` beside the other `module*` refs so the active inspector tab survives navigation to Edit and back without persisting to disk.
- **`frontend/rollchrome/src/views/Develop.vue`**:
  - **Floating inspector (`aside.controls-panel.panel--floating`)**: added `panel--floating`, inset 12 px (`--space-3`) from the top, bottom, and right of `.workspace` via `.workspace` padding (`padding: var(--space-3) var(--space-3) var(--space-3) 0`), preserving `.controls-panel` width (`var(--settings-width, 360px)`).
  - **Inspector tabs**: added `<SegmentedControl role="tabs" size="sm" label="Settings" id-prefix="develop-tab" />` with Look, Light, and Output options, backed by `moduleInspectorTab`. Each tab panel is a `role="tabpanel"` with `aria-labelledby` and `v-show`, scrolling inside itself (`overflow-y: auto; min-height: 0; display: grid; grid-auto-rows: max-content; align-content: start`).
  - **Look tab**: added the `.section.film-card` (`data-testid="film-card"`) showing `lastClicked`'s look name in Share Tech Mono 18 px `--text-heading`, maker and group (`Colour negative`, `Slide`, `Motion picture`, `Black and white`) in `--text-muted` 13 px, tungsten status line (`Tungsten · blue in daylight` / `Tungsten · 85B filter on`), and `data-testid="film-credit"` inside the card; when selection holds multiple looks, shows `"Mixed looks"` and nothing else. Followed by Film look picker, Grain, 85B filter, and Save as LUT.
  - **Light tab**: removed `data-testid="light-group"` and grouped controls into four `CollapsibleSection`s (`section-exposure` **EXPOSURE**, `section-white-balance` **WHITE BALANCE**, `section-tone` **TONE**, `section-detail` **DETAIL**), all open by default with `:show-reset="false"` and `:changed` wired to dedicated computeds (`isExposureChanged`, `isWhiteBalanceChanged`, `isToneChanged`, `isDetailChanged`) where mixed values count as changed.
  - **Output tab**: placed format, quality, long edge, output folder, and destination note inside a `.section` headed **OUTPUT**.
  - **Footer (`footer.actions-box.controls-footer`)**: kept outside the scrolling panels at the bottom of the inspector with scope radios, Dry run (`.secondary`), Develop (`.primary`), and gate explanation.
  - **Stage**: removed `.preview-box` / `.preview-display` panel border and background so the photograph sits on `--void`; wrapped `preview-img` in `.preview-frame` with four 14 px, 1 px `--text-muted` L-shaped `.crop-mark` spans (`aria-hidden="true"`, `pointer-events: none`).
- **`frontend/rollchrome/scripts/check-develop.mjs`**:
  - Inserted tab clicks before steps that interact with controls on another tab, updated step 37's container selector from `[data-testid="light-group"]` to `#develop-tab-light-panel` (scoping the 5-slider order check to `section-white-balance` and `section-tone`), and added checks 45–49 plus the 4 QL-3b screenshots (`44` → `49` checks).

### Deviations and why

1. **`.inspector-tabs :deep(.segmented__option)` height (`Develop.vue`):** Passed `size="sm"` to `SegmentedControl` as briefed, and added `min-height: 40px; height: 40px;` on `.inspector-tabs :deep(.segmented__option)` in `Develop.vue` because `check:develop` step 9 (which is untouched per the brief) asserts every visible `<button>` has `height >= 39.5px`. `SegmentedControl.vue` itself was not modified for this.
2. **Step 37 selector (`check-develop.mjs`):** Because `data-testid="light-group"` was removed as briefed, step 37 now locates `#develop-tab-light-panel` and queries `[data-testid="section-white-balance"] input[type="range"], [data-testid="section-tone"] input[type="range"]` to keep the exact 5-slider order assertion intact.

### `check-develop.mjs` diff (count: 44 → 49)

```diff
--- a/frontend/rollchrome/scripts/check-develop.mjs
+++ b/frontend/rollchrome/scripts/check-develop.mjs
@@ -224,6 +224,7 @@ try {
   await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
   await page.waitForTimeout(100);
 
+  await page.getByRole('tab', { name: 'Light' }).click();
   const exposureInput = page.locator('[data-testid="exposure-slider-number"]');
   await exposureInput.fill('1.5');
   await exposureInput.dispatchEvent('change');
@@ -312,6 +313,7 @@ try {
 
   // 6a. Change look
   console.log('  Testing lock on look change...');
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.selectOption('[data-testid="look-select"]', 'builtin:fujifilm-provia');
   await page.waitForTimeout(100);
 
@@ -334,6 +336,7 @@ try {
 
   // 6b. Change exposure
   console.log('  Testing lock on exposure change...');
+  await page.getByRole('tab', { name: 'Light' }).click();
   await exposureInput.fill('-1.0');
   await exposureInput.dispatchEvent('change');
   await page.waitForTimeout(100);
@@ -354,6 +357,7 @@ try {
 
   // 6c. Change format
   console.log('  Testing lock on format change...');
+  await page.getByRole('tab', { name: 'Output' }).click();
   const tiffRadio = page.locator('[data-testid="format-tiff"]');
   await tiffRadio.click();
   await page.waitForTimeout(100);
@@ -512,6 +516,7 @@ try {
   });
 
   // Photo 3 is selected; burst of 10 exposure changes
+  await page.getByRole('tab', { name: 'Light' }).click();
   for (let i = 1; i <= 10; i++) {
     const val = (i * 0.2).toFixed(1);
     await exposureInput.fill(val);
@@ -740,6 +745,7 @@ try {
   // 16. Film groups (Colour negative, Slide, Motion picture, Black and white), existing groups unchanged (QL-1b)
   // -------------------------------------------------------------------------
   console.log('16. Checking look picker film groups and existing groups...');
+  await page.getByRole('tab', { name: 'Look' }).click();
   const optgroupLabels = await lookSelect.locator('optgroup').evaluateAll((els) =>
     els.map((el) => el.getAttribute('label')),
   );
@@ -914,8 +920,10 @@ try {
 
   // Select photo 2 and set Neutral (Rollchrome) so Rollchrome's NR default (25) is active
   await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click();
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.selectOption('[data-testid="look-select"]', 'neutral-rollchrome');
   await page.waitForTimeout(100);
+  await page.getByRole('tab', { name: 'Light' }).click();
 
   if (!(await noiseSlider.isVisible())) {
     failures.push('Noise reduction slider must be visible');
@@ -926,15 +934,19 @@ try {
   }
 
   // Camera look
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.selectOption('[data-testid="look-select"]', 'builtin:fujifilm-classic-chrome');
   await page.waitForTimeout(100);
+  await page.getByRole('tab', { name: 'Light' }).click();
   if (!(await noiseSlider.isVisible())) {
     failures.push('Noise reduction slider must be visible for a camera look');
   }
 
   // Film look
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.selectOption('[data-testid="look-select"]', 'film:kodak_portra_160');
   await page.waitForTimeout(100);
+  await page.getByRole('tab', { name: 'Light' }).click();
   if (!(await noiseSlider.isVisible())) {
     failures.push('Noise reduction slider must be visible for a film look');
   }
@@ -1008,6 +1020,7 @@ try {
   // 23. "None (neutral)" is developed as neutral; "Skip" leaves the photograph out (DV-7)
   // -------------------------------------------------------------------------
   console.log('23. Checking None (neutral) is sent as neutral and Skip as null...');
+  await page.getByRole('tab', { name: 'Look' }).click();
   const lookSelect23 = page.locator('[data-testid="look-select"]');
   await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
   await page.waitForTimeout(100);
@@ -1051,6 +1064,7 @@ try {
   // 24. Output settings lock Run and reach the dry run (DV-7)
   // -------------------------------------------------------------------------
   console.log('24. Checking JPEG + TIFF, long edge and output folder lock Run and reach the dry run...');
+  await page.getByRole('tab', { name: 'Output' }).click();
   const outputSteps24 = [
     ['JPEG + TIFF', async () => page.locator('[data-testid="format-both"]').check()],
     ['long edge', async () => page.locator('[data-testid="long-edge-input"]').fill('2048')],
@@ -1131,6 +1145,7 @@ try {
   // -------------------------------------------------------------------------
   console.log('27. Checking Save as LUT shows only for a film look, ticked for tungsten...');
   await page.waitForTimeout(700); // let the stub's job from check 26 finish
+  await page.getByRole('tab', { name: 'Look' }).click();
   const lookSelect27 = page.locator('[data-testid="look-select"]');
   const saveLut = page.locator('[data-testid="save-lut"]');
   const lutNeutral = page.locator('[data-testid="lut-neutral"]');
@@ -1188,6 +1203,7 @@ try {
   // 30. Lens correction (DV-9)
   // -------------------------------------------------------------------------
   console.log('30. Checking lens correction defaults on, reaches dry run and preview, and locks Run...');
+  await page.getByRole('tab', { name: 'Light' }).click();
   const lensBox = page.locator('[data-testid="lens-correction"]');
   await page.locator('.thumbnail-card[data-filename="DSCF0004.RAF"]').click();
   await page.waitForTimeout(150);
@@ -1228,8 +1244,10 @@ try {
   console.log('31. Checking capture sharpening defaults to 50, reaches the dry run, and locks Run...');
   const sharpenNumber = page.locator('[data-testid="sharpen-slider-number"]');
   await page.locator('.thumbnail-card[data-filename="DSCF0005.RAF"]').click();
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.selectOption('[data-testid="look-select"]', 'neutral-rollchrome');
   await page.waitForTimeout(150);
+  await page.getByRole('tab', { name: 'Light' }).click();
   const shown31 = await sharpenNumber.inputValue().catch(() => null);
   if (Number(shown31) !== 50) {
     failures.push(`Capture sharpening must show 50 for a new photograph, got "${shown31}"`);
@@ -1523,6 +1541,7 @@ try {
     failures.push(`Apple neutral must be selected by default, got ${JSON.stringify(initialLookVal35)}`);
   }
 
+  await page.getByRole('tab', { name: 'Light' }).click();
   const nrTag35 = await page.locator('[data-testid="noise-slider-tag"]').textContent();
   const sharpTag35 = await page.locator('[data-testid="sharpen-slider-tag"]').textContent();
   if (nrTag35?.trim() !== 'Apple' || sharpTag35?.trim() !== 'Apple') {
@@ -1588,8 +1607,10 @@ try {
   }
 
   // Switch to Neutral (Rollchrome) -> tags disappear, Rollchrome defaults (25, 50) appear
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.locator('[data-testid="look-select"]').selectOption('neutral-rollchrome');
   await page.waitForTimeout(200);
+  await page.getByRole('tab', { name: 'Light' }).click();
   if (
     (await page.locator('[data-testid="noise-slider-tag"]').count()) !== 0 ||
     (await page.locator('[data-testid="sharpen-slider-tag"]').count()) !== 0
@@ -1635,7 +1656,7 @@ try {
   // 37. Light group order, initial as-shot temperature, and track marker (QL-2)
   // -------------------------------------------------------------------------
   console.log('37. Checking Light group order, initial as-shot temperature, and track marker...');
-  const lightGroup = page.locator('[data-testid="light-group"]');
+  const lightGroup = page.locator('#develop-tab-light-panel');
   if (!(await lightGroup.isVisible())) {
     failures.push('Light group must be visible');
   } else {
@@ -1648,7 +1669,7 @@ try {
       );
     // Input elements have data-testid="<id>-slider"; check their exact order
     const inputOrder = await lightGroup
-      .locator('input[type="range"]')
+      .locator('[data-testid="section-white-balance"] input[type="range"], [data-testid="section-tone"] input[type="range"]')
       .evaluateAll((els) => els.map((el) => el.getAttribute('data-testid')));
     const expectedOrder = [
       'temperature-slider-slider',
@@ -1748,11 +1769,15 @@ try {
   console.log('41. Checking Apple neutral limits Highlights to -100..0 and clamps positive values...');
   await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
   await page.waitForTimeout(100);
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.locator('[data-testid="look-select"]').selectOption('neutral-rollchrome');
   await page.waitForTimeout(100);
+  await page.getByRole('tab', { name: 'Light' }).click();
   await setSlider('highlights-slider', 50);
+  await page.getByRole('tab', { name: 'Look' }).click();
   await page.locator('[data-testid="look-select"]').selectOption('');
   await page.waitForTimeout(150);
+  await page.getByRole('tab', { name: 'Light' }).click();
 
   const appleHlMax = await page.locator('[data-testid="highlights-slider-slider"]').getAttribute('max');
   const appleHlTitle = await page.locator('[data-testid="highlights-slider-slider"]').getAttribute('title');
@@ -1771,6 +1796,7 @@ try {
   // 42. 85B daylight filter checkbox absent on Portra 400, present on Vision3 500T (QL-1c)
   // -------------------------------------------------------------------------
   console.log('42. Checking 85B filter checkbox visibility on Portra 400 vs Vision3 500T...');
+  await page.getByRole('tab', { name: 'Look' }).click();
   const daylightFilter = page.locator('[data-testid="daylight-filter"]');
   await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
   await page.waitForTimeout(100);
@@ -1823,6 +1849,210 @@ try {
   if (!dfIndeterminate || !dfMixedVisible) {
     failures.push(`Mixed 85B filter selection must show indeterminate and mixed indicator (indeterminate=${dfIndeterminate}, mixedVisible=${dfMixedVisible})`);
   }
+
+  // -------------------------------------------------------------------------
+  // 45–49. Inspector tabs, film card, section changed dots, viewport/no-scroll, unmount/remount, QL-3b screenshots
+  // -------------------------------------------------------------------------
+  ...
@@ -1837,5 +2067,5 @@ if (failures.length > 0) {
   }
   process.exit(1);
 } else {
-  console.log('\ncheck:develop PASSED: all 44 checks verified successfully.');
+  console.log('\ncheck:develop PASSED: all 49 checks verified successfully.');
 }
```

No other check script was modified.

### Gate outputs (each command's own exit code, per-check log files, on battery at 100%)

| Gate | Exit | Actual output / count |
|---|---:|---|
| `npm --prefix frontend/shared run build` | 0 | `tsc` clean |
| `npm --prefix frontend/shared run check:shape` | 0 | `55 files (126 border-radius, 15 box-shadow, 3515 .vue style declarations)` — `0 violations` |
| `npm --prefix frontend/web run typecheck` | 0 | `vue-tsc --build --force` clean |
| `npm --prefix frontend/desktop run typecheck` | 0 | `vue-tsc --build --force` clean |
| `npm --prefix frontend/rollchrome run typecheck` | 0 | `vue-tsc --build --force` clean |
| `npm --prefix frontend/rollchrome run build` | 0 | `134 modules transformed`, `index.css 95.95 kB`, `index.js 355.98 kB` |
| `npm --prefix frontend/rollchrome run check:transport` | 0 | `41 files, no view reaches the network directly and no HTTP client is imported` |
| `npm --prefix frontend/rollchrome run check:develop` | 0 | `all 49 checks verified successfully` (44 existing + 5 new QL-3b checks) |
| `npm --prefix frontend/rollchrome run check:shell` | 0 | `147 assertions passed` |
| `npm --prefix frontend/rollchrome run check:strip` | 0 | `72 assertions passed` |
| `npm --prefix frontend/rollchrome run check:edit-layout` | 0 | `61 assertions passed` |
| `npm --prefix frontend/rollchrome run check:batch-layout` | 0 | `64 assertions passed` |
| `npm --prefix frontend/rollchrome run check:edit-folder` | 0 | `42 assertions passed` |
| `npm --prefix frontend/rollchrome run check:viewing` | 0 | `PASSED all 18 viewing requirements successfully` |
| `npm --prefix frontend/rollchrome run check:edit` | 0 | `PASSED all checks` |
| `npm --prefix frontend/rollchrome run check:bulk-lut` | 0 | `PASSED cleanly: all acceptance assertions and benchmarks verified` |
| `npm --prefix frontend/rollchrome run check:colour` | 0 | `PASSED: all 11 colour tool checks passed cleanly` |
| `npm --prefix frontend/rollchrome run check:history` | 0 | `16 / 16` assertions `PASSED` |
| `npm --prefix frontend/rollchrome run check:versions` | 0 | `14 / 14` assertions `PASSED` |
| `npm --prefix frontend/rollchrome run check:detail` | 0 | `13/13` assertions `PASSED` |
| `npm --prefix frontend/rollchrome run check:export` | 0 | `11 browser assertions`, `Failures: 0` |
| `npm --prefix frontend/rollchrome run check:point` | 0 | `11/11` assertions `PASSED` |
| `npm --prefix frontend/rollchrome run check:masks` | 0 | `13/13` assertions `PASSED` |
| `npm --prefix frontend/rollchrome run check:local-detail` | 0 | `8 assertions passed cleanly` |
| `npm --prefix frontend/rollchrome run check:object` | 0 | `15 assertions with 0 failures` |
| `npm --prefix frontend/rollchrome run check:people` | 0 | `7/7` assertions `PASSED` |
| `cargo build --workspace` | 0 | `Finished dev profile [unoptimized + debuginfo] target(s) in 2m 31s` |

### Screenshots for the owner

- `frontend/rollchrome/layout-proof/ql3b/develop-look.png`
- `frontend/rollchrome/layout-proof/ql3b/develop-light.png`
- `frontend/rollchrome/layout-proof/ql3b/develop-light-changed.png`
- `frontend/rollchrome/layout-proof/ql3b/develop-output.png`

### Left unverified

- Interactive launch of the native macOS Tauri `rollchrome-desktop` binary (browser checks run in headless Chromium).
- Light theme (`[data-theme="light"]`) visual rendering of Develop's floating glass inspector.

---

## Review

*Written by the architect.*

### Review 1 — 2026-12-14 · **Changes requested**

**What was checked.** Every gate re-run on `f2279b0`, each command's own exit code from a per-command log: shared
build, `check:shape` (0 violations), the three front ends' typecheck, build and `check:transport` (25 / 27 / 41),
`check:layout`, `check:ingest`, and every Rollchrome browser check: `check:develop` **49**, `check:shell` 147,
`check:strip` 72, `edit-layout` 61, `batch-layout` 64, `edit-folder` 42, `edit`, `bulk-lut`, `viewing` 18, `colour`
11, `history` 16, `versions` 14, `detail` 13, `export` 11, `point` 11, `masks` 13, `local-detail` 8, `object` 15,
`people` 7; `cargo build --workspace`. All exit 0, every count as reported.

The `check-develop.mjs` diff: the inserted tab clicks are the only edits to existing steps, apart from step 37's
locator, whose five-slider order assertion is intact (deviation 2, accepted). The 40 px tab height (deviation 1) is
accepted: step 9's rule predates this step. `SegmentedControl` gained only `idPrefix`. No lockfile, no Rust, no new
dependency. The four screenshots were looked at.

**Changes requested.**

1. **The photograph no longer fills the stage.** In `develop-look.png` and `develop-light-changed.png` the preview is a
   small square in the middle of an empty stage; in QL-3a's `develop-1440.png` the same harness image filled it.
   Cause: to put crop marks on the image, `.preview-img` went from `width: 100%; height: 100%; object-fit: contain`
   to `width: auto; height: auto; max-width/max-height: 100%`, so an image smaller than the stage is shown at its
   natural size and never scaled up. Real previews smaller than the stage (a large window, a Retina display) would
   do the same. DV-17's rule is that the preview uses the window.
   Fix it so the image is **scaled to fit the stage, up or down, keeping its aspect ratio, with the crop marks on
   the image's corners**. One way: on the image's `load`, put `naturalWidth / naturalHeight` in a CSS variable and
   give `.preview-frame` `aspect-ratio: var(--preview-ar)`, `height: 100%`, `max-width: 100%` (or the width-bound
   equivalent), with the image at `width: 100%; height: 100%`. Any approach that meets the assertion below is fine.
   **Add an assertion to `check-develop.mjs`** (a new numbered step, after 49): at 1440×900 and 1920×1080, the
   `preview-image` element's bounding box touches the preview display's box on two opposite sides (within 2 px)
   and lies inside it on the other two; and each crop mark's outer corner is within 2 px of the image's matching
   corner. This is the assertion step 32 should have had: it measures the image, not its container.
2. **Step 48's `.content` reading is empty in this harness.** `document.querySelector('.content')?.scrollTop ?? 0`
   reads 0 when there is no `.content`, and the Develop harness has none, so that half of the assertion cannot
   fail. Remove the `?? 0` fallback and measure what the harness has: `document.scrollingElement.scrollTop` must be
   0 and `scrollHeight <= innerHeight + 1`. Add a one-line comment that the shell's `.content` is measured by
   `check:strip`.

After the changes: `check:develop` (50), `check:strip` 72, `check:viewing` 18, `check:shell` 147, `check:shape`,
Rollchrome typecheck and build, with exit codes; re-take the four screenshots. Add **Report 2** under this review.

---

## Report 2

*Written by the implementer in response to Review 1.*

### What was done

1. **Preview scales to fit stage with crop marks on corners (`frontend/rollchrome/src/views/Develop.vue`):**
   - Recorded `previewAspectRatio` (`naturalWidth / naturalHeight`) on `preview-image` `@load` and tracked `previewDisplayEl` dimensions via `ResizeObserver` (`stageSize`).
   - Computed `previewFrameStyle` on `.preview-frame` to bind `height: 100%; width: auto; aspectRatio` when `stageSize.w / stageSize.h >= previewAspectRatio` and `width: 100%; height: auto; aspectRatio` otherwise, with `.preview-img` at `width: 100%; height: 100%; object-fit: contain`. This scales any preview up or down to touch two opposite sides of `.preview-display` while keeping its aspect ratio and keeping the four `.crop-mark` spans aligned to the image's corners.
2. **Step 48 and new step 50 (`frontend/rollchrome/scripts/check-develop.mjs`):**
   - Step 48: removed `document.querySelector('.content')?.scrollTop ?? 0` and now measures `document.scrollingElement?.scrollTop` and `scrollHeight <= innerHeight + 1`, with a comment noting `.content` is measured by `check:strip`.
   - Step 50 (new, `49` → `50` checks): at `1440×900` and `1920×1080`, asserts `preview-image` lies inside `preview-display`, touches two opposite sides within 2 px, and each of `.crop-mark--tl`, `--tr`, `--bl`, `--br` has its outer corner within 2 px of the matching corner of `preview-image`.
3. **Re-took the four QL-3b screenshots** (`frontend/rollchrome/layout-proof/ql3b/develop-look.png`, `develop-light.png`, `develop-light-changed.png`, `develop-output.png`).

### Gate outputs (each command's own exit code, per-check log files)

| Gate | Exit | Actual output / count |
|---|---:|---|
| `npm --prefix frontend/shared run check:shape` | 0 | `55 files (126 border-radius, 15 box-shadow, 3513 .vue style declarations)` — `0 violations` |
| `npm --prefix frontend/rollchrome run typecheck` | 0 | `vue-tsc --build --force` clean |
| `npm --prefix frontend/rollchrome run build` | 0 | `index.css 95.92 kB`, `index.js 356.62 kB` |
| `npm --prefix frontend/rollchrome run check:develop` | 0 | `all 50 checks verified successfully` |
| `npm --prefix frontend/rollchrome run check:strip` | 0 | `72 assertions passed` |
| `npm --prefix frontend/rollchrome run check:viewing` | 0 | `PASSED all 18 viewing requirements successfully` |
| `npm --prefix frontend/rollchrome run check:shell` | 0 | `147 assertions passed` |

### Review 2 — 2026-12-14 · **Approved**

Both items done (`4fdb3f0`), in `Develop.vue` and `check-develop.mjs` only.

1. The preview frame takes the image's aspect ratio and fits the stage (height- or width-bound by a
   `ResizeObserver` on the stage); the image is `width/height: 100%`. **Step 50 was proven against the old code**:
   with `Develop.vue` from `f2279b0` put back, `check:develop` fails step 50 (a 64×64 image in a 1032×588 stage at
   1440×900, and 64×64 in 1512×768 at 1920×1080), exit 1; with `4fdb3f0` it passes. `develop-look.png` shows the
   photograph filling the stage with the marks on its corners.
2. Step 48 now measures `document.scrollingElement`, which the harness has, with a comment pointing at
   `check:strip` for the shell's `.content`.

Re-run by the architect on `4fdb3f0`, each with its own exit code: `check:shape` 0 violations; Rollchrome typecheck
and build; `check:develop` **50**, `check:shell` 147, `check:strip` 72, `edit-layout` 61, `batch-layout` 64,
`edit-folder` 42, `edit`, `bulk-lut`, `viewing` 18, `colour` 11, `history` 16, `versions` 14, `detail` 13, `export`
11, `point` 11, `masks` 13, `local-detail` 8, `object` 15, `people` 7; web and desktop typecheck; `cargo build
--workspace`. All exit 0.

Found on the way, **not this step's**: the film credit line in the Look tab says "spektrafilm (GPL-3.0)" for every
film look, including the 40 stocks on Qlick Lab's engine since QL-1b. It is hard-coded; fixing it needs the
engine in `BuiltinLookInfo`. Recorded in `docs/known-gaps.md`.
