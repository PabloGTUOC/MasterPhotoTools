# QL-3 · "Blade Runner, rounded": design note

> **Written 2026-12-02** by the architect, for the owner to decide on before any screen changes. Plan:
> [`qlick-lab-plan.md`](qlick-lab-plan.md), step QL-3. The owner: *"I like the Blade Runner style but I want to mix
> with this 'rounded' one."* The mockup is a private design canvas, https://claude.ai/artifact/Ah1tv6RiG15eCbbwWi2BiS (Develop proposed, and a token sheet today vs proposed); this note is the decisions
> behind it.

## What each look brings

**Rollchrome today (Blade Runner):** void black, phosphor green and amber, monospace type (VT323, Share Tech Mono,
IBM Plex Mono), scanlines, square corners (≤ 2 px by rule), depth by border and luminance only. It reads as a
terminal. On Develop it also reads as a form: one long column of labelled controls, every one the same weight.

**Qlick Lab (rounded):**

- **Floating panels:** the inspector is a card inset from the window, with 12–14 px corners, over the dark stage.
- **Pill controls:** segmented switches (Develop / Emulsion, Library / Lab / Print), and round slider thumbs on thin
  tracks.
- **Grouped sections:** small uppercase heads (WHITE BALANCE, TONE, COLOR), collapsible, with a red dot when
  something in them is changed.
- **Tracks that show what they do:** temperature runs blue → amber, tint green → magenta. A changed value is
  underlined, with a reset arrow beside it.
- **The film card:** the stock's swatch, its name, "ISO 400 · Colour negative", and the print it goes onto, at the
  top of the panel.
- **The photograph** sits alone on black with thin crop marks at its corners, and a one-line EXIF caption above it.

## The proposal: keep the voice, take the shape

| Keep from Rollchrome | Take from Qlick Lab |
|---|---|
| The palette: void, phosphor, amber, neon red; dark canonical | Floating, inset panels with rounded corners |
| The type: VT323 for display, Share Tech Mono for labels, Plex Mono for values | Pill segmented controls and round slider thumbs |
| Glow on headings and status only; scanlines, once | Sections with small caps heads, a dot when changed, collapsible |
| Tokens only, never a raw hex | Coloured tracks for temperature and tint; changed values marked, with a reset |
| Self-hosted fonts | The film card at the top of Develop's panel |
| 16 px form controls, 44 px targets | Crop marks and an EXIF line on the stage |

In one sentence: **a terminal built from rounded glass.** The colours and letters stay Rollchrome's; the furniture
becomes Qlick Lab's.

## The token changes

The rule *"border-radius above 2 px is prohibited"* is replaced by *"radius from the scale only"*:

| Token | Value | For |
|---|---|---|
| `--radius-none` | 0 | the photograph, the histogram, the filmstrip frames: anything that is the picture |
| `--radius-sm` | 6 px | inputs, buttons, chips, number fields |
| `--radius-md` | 10 px | cards (the film card, a section), the thumbnails' selection ring |
| `--radius-lg` | 14 px | floating panels |
| `--radius-pill` | 999 px | segmented controls, slider thumbs, toggles, badges |

Note that `--radius-pill` exists today at 2 px. It changes meaning, so every use of it is checked in the change.

Panels gain one surface:

- `--glass: rgba(17, 17, 24, 0.72)` with `backdrop-filter: blur(20px) saturate(140%)`;
- `--glass-edge: 1px solid rgba(200, 200, 232, 0.10)`;
- a 1 px top highlight `rgba(240, 240, 255, 0.06)`.

The rule *"no drop shadows"* gains **one** exception, `--lift: 0 12px 40px rgba(0, 0, 0, 0.45)`, for floating panels
only, because glass over a dark photograph does not separate by border alone. Phosphor and amber glows stay as they
are.

Two tracks join the photographic tokens, beside `--channel-*`:

- `--track-temperature: linear-gradient(90deg, #4d8dff, #c8c8e8, #ffb347)`
- `--track-tint: linear-gradient(90deg, #3ddc84, #c8c8e8, #ff4dd2)`

They name what they show, like the histogram's channels, and stay the same in light mode.

## Develop, re-laid

- **Top bar:** the folder path and Choose on the left; the three screens (Develop · Edit · Batch) as one pill switch
  in the centre; the photograph count and Select all on the right.
- **Stage:** the photograph on void, crop marks, the EXIF line above (camera · ISO · shutter · focal length) and the
  file name at the right. No panel border around it.
- **Inspector:** a floating glass card on the right, inset 12 px, 360 px wide, scrolling inside itself.
  1. The histogram.
  2. A pill switch, **Look · Light · Output**, in place of today's single long column.
  3. Under **Look**:
     - the film card (swatch, name, ISO and kind, "printed on");
     - grain;
     - the 85B switch, for tungsten stocks;
     - the look picker, as today, grouped.
  4. Under **Light**, sections with small caps heads and the changed-dot:
     - EXPOSURE;
     - WHITE BALANCE (temperature, tint, as-shot marker);
     - TONE (contrast, highlights, shadows);
     - DETAIL (noise reduction, capture sharpening, lens correction).
  5. Under **Output**: format, quality, long edge, folder, scope.
- **Footer of the inspector:** Dry run and **Develop** (the primary, phosphor) are always visible, as UI-5 made Batch's.
- **Filmstrip:** below the stage, rounded `--radius-md` selection ring, the look's name under each frame.
- **Review summary and progress** move into the status strip and a drawer that opens from it. That is UI-6's
  pattern; they no longer push the stage up.

## Scope: the owner decides

1. **Rollchrome only, or both applications?** The tokens live in `frontend/shared`, used by PhotoTools' web and
   desktop screens too. **Recommended: Rollchrome only**, by a `rollchrome-shape.css` layer that Rollchrome imports
   after `style.css` and that overrides the radius, glass and lift tokens. PhotoTools is a file tool used on a phone
   as well; its rules hold there, and `check:layout` stays untouched.
2. **The one shadow** (`--lift`): accept it, or keep panels flat with a brighter edge instead?
3. **Develop's three tabs** (Look · Light · Output): accept, or keep one column with collapsible sections?
4. **Edit and Batch** are frozen by the rescope. With the new tokens they change shape automatically, corners and
   panels, but not layout. Accept that, or keep them out of the new layer?

## How it gets built (after the owner decides)

- **QL-3a:** the token layer and the shared components (buttons, inputs, slider, segmented control, section, card),
  with `check:shell` and the Develop, Edit and Batch layout checks still passing. Their screenshots go to the owner.
- **QL-3b:** Develop re-laid as above, with `check:develop` extended for the tabs, the film card and the
  always-visible actions.
- `CLAUDE.md`'s design-language section is rewritten in QL-3a: the radius and shadow rules change, and the reasons
  go with them.

## The owner's decisions (2026-12-02)

*"Your design proposal is great, we are taking it for both Rollchrome and the webapp, always round corners, one drop
shadow behind the floating panel … I like your proposal in the mock up!"*

1. **Scope: both applications.** The shared tokens change, so PhotoTools' web and desktop screens take the shape
   too. This supersedes the recommendation above of a Rollchrome-only layer.
2. **The one shadow, `--lift`:** accepted, for floating panels only.
3. **Develop's tabs (Look · Light · Output):** as in the mockup.
4. **Edit and Batch:** rounded too, *"always round corners"*. Only the picture itself stays square.

Built as **QL-3a** (tokens, shared components, a `check:shape` gate; [brief](../briefs/QL-3a.md)), then **QL-3b**
(Develop re-laid).
