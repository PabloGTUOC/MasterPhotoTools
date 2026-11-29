# Rollchrome interface review, second pass

> **Written 2026-11-29** by the architect, at the owner's request: *"I believe we can still improve the UI of
> the apps."* The [first review](ui-review.md) (2026-11-23) and [`app-layout.md`](app-layout.md) led to UI-1
> to UI-9, all built: the page no longer scrolls, nothing is clipped, the actions stay on screen, and every
> `check:*` script that asserts this passes today. This pass looks for what is still wrong once those are fixed.

## How it was reviewed

- **Rendered:** `check:shell`, `check:edit-layout`, `check:edit-folder`, `check:batch-layout`, `check:strip`
  and `check:develop` were run on `main` (`ad34a87`). All pass. Their screenshots, at 1024×700, 1280×800 and
  1920×1080, are what this review looked at.
- **Read:** the Rollchrome views and components and the shared styles, against Vercel's Web Interface
  Guidelines and the project's own design rules (`CLAUDE.md`, "The design language").
- **Measured:** text contrast from `tokens.css`, by the WCAG formula.
- **Not covered:** the harnesses use flat stand-in images, so nothing here is about how photographs look.
  PhotoTools' two front ends were not reviewed.

## What is already right

Checked and found sound, so no step is needed:

- **Focus.** Every `outline: none` in Rollchrome (12 places) has a replacement: a border colour on
  fields, a `::after` bar on the three dividers.
- **Motion.** `base.css` honours `prefers-reduced-motion`. No `transition: all`.
- **Semantics.** No `<div>` or `<span>` with a click handler. The rail has `aria-label`s.
- **Layout.** No clipped control, no page scroll, the primary actions always visible: the UI checks
  assert these, and they pass.

## Findings

Ranked by how often the owner meets them.

### 1. Edit at 1280×800: the panel shows almost no adjustments

At 1280×800 (`edit-folder-1280.png`), the panel opens with:

| Block | Height |
|---|---|
| "Adjustments" and Reset all | ~60 px |
| Preset: the select and five buttons in two rows | ~180 px |
| Histogram, with its five channel buttons and the clipping line | ~240 px |
| **Basic: only its header is visible** | ~40 px |

Of a panel about 545 px tall, the first slider is below the fold. Every edit starts with a scroll. The
preset block is the main cost: five full-width buttons for actions used rarely (Save, Rename, Delete,
Copy, Paste).

### 2. The rail's inactive tabs fail contrast

The two inactive tabs ("01 DEV", "03 BAT") use `--text-disabled` (`#4a4a6a`) on the rail's surface
(`#111118`): **2.2 : 1**. WCAG AA needs 4.5 : 1 for text. They are not disabled, they are the navigation,
and the colour says otherwise. `--text-muted` (`#8a8aaa`) gives **5.6 : 1** and keeps the hierarchy (active
stays phosphor).

The labels are 11 px abbreviations (DEV, EDT, BAT). The `aria-label`s are full words. A `title` with the
full name would help a mouse user too.

### 3. The status strip is set in the display face at 12 px

The strip is where every result now appears (app-layout rule 3): "Dry run · 5 to develop · 1 skipped".
It uses `--font-ui` (Orbitron) at 12 px in `--text-muted`. Orbitron is a wide display face; at 12 px its
rounded glyphs blur `5`, `S` and `6`, and it is the hardest text on the screen to read. The design rule
keeps display treatment for headings at display size. The strip's message should use `--font-label`
(Share Tech Mono) or `--font-body`; the version and clock at the right end can stay as they are.

### 4. Develop's settings mix three label styles

In the settings column (`strip-develop-1920.png`):
- Slider labels are uppercase, tracked: EXPOSURE, NOISE REDUCTION.
- Field labels are small sentence case: "Film look", "Quality", "Long edge (px)".
- The output box's heading is a larger sentence-case "Output settings", while every other box heading in
  the app is uppercase.

"Long edge (px)" also wraps to two lines beside its field at every width. One label style
(`.field-label`, uppercase) and one box-heading style throughout would make the column read as one form.

### 5. The filmstrip's labels do not line up

In Edit's filmstrip (and Develop's), a card with a second line ("edited", a look name) lifts its file
name: `second.jpg` sits 17 px above `sample.jpg` and `third.tif`. The thumbnails' tops also differ. Names
on one baseline and the second line below them, empty or not, would make the strip read as a row.

### 6. Batch is a form with empty space

At 1920×1080 (`batch-layout-1920.png`):
- The sources field (`PathListField`: a textarea, with a picker that adds to it) is stretched to fill the
  column: 580 px tall for two paths.
- The right column has about 650 px of nothing between its description and the actions.

Develop and Edit show the photographs they will work on (app-layout rule 4). Batch shows only the paths;
the "sample frame preview strip" appears only after a dry run. The field could take its natural height
(a few lines, growing with its content), and the space below it could show the sources' photographs
before a dry run, as Develop's filmstrip does.

### 7. Small things

- `Edit.vue:6064` falls back to a raw hex (`var(--accent, #3b82f6)`): the design rule is tokens only, and
  `--accent` always exists.
- `GeometrySection.vue:174–179`: a select at 13 px; the rule is 16 px for form controls.
- Numbers in the settings (`0,0`, `25`, `95`) are not `tabular-nums`, so they shift width as a slider moves.
  `tabular-nums` appears five times in the whole app.

## Proposed steps

| Step | What | Size |
|---|---|---|
| **UI-10** | **Readable chrome.** Rail inactive tabs to `--text-muted` with a `title`. The strip's message in `--font-label`. One label style and one box-heading style in Develop's settings, "Long edge" on one line. Filmstrip names on one baseline. The raw hex, the 13 px select, `tabular-nums` on every slider's value. A check measures the rail's contrast and the filmstrip's baselines. | Small |
| **UI-11** | **Edit's panel opens on the adjustments.** The preset block becomes one row: the select and a "⋯" menu holding Save, Rename, Delete, Copy and Paste. The histogram's default height drops to about 120 px (it already collapses and remembers). Acceptance: with the histogram open, Basic's first slider is fully visible at 1280×800 and at 1024×700. | Small |
| **UI-12** | **Batch shows what it will grade.** The sources field takes its natural height; the photographs in the sources show below it as a strip before any dry run. | Small to medium |

UI-10 and UI-11 are independent and can go to agy in either order. UI-12 is the least used screen.

## Questions for the owner

1. **The rail's abbreviations.** Keep DEV / EDT / BAT (with a tooltip), or full words in a wider rail
   (about 72 px instead of 56)?
2. **Presets in a menu (UI-11).** Copy and Paste settings are used more than Save and Rename. Should they
   stay as two visible buttons beside the select, with the rest in the menu?
3. **PhotoTools' front ends.** This pass covered Rollchrome. Review the web app and the ingest screen next?
