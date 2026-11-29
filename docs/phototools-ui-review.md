# PhotoTools interface review

> **Written 2026-11-29** by the architect, at the owner's request after the
> [second Rollchrome review](rollchrome/ui-review-2.md): *"yes"* to reviewing PhotoTools' front ends next.
> Covers the web app (the archive tools, served by the server) and the desktop app's ingest grid.

## How it was reviewed

- **Rendered:** `check:layout` (10 routes at 390×844, the phone), the same script at **1440×900** (a laptop
  browser; a scratch copy, not committed), and `check:ingest` (the ingest grid's harness, 400 shots).
- **Read:** `frontend/web/src/App.vue`, the shared views and styles, against Vercel's Web Interface
  Guidelines and `CLAUDE.md`'s design language.
- **Not covered:** the harness has no server, so every screen shows "server unreachable" and no results. How
  a tool's preview and results look was not seen. The desktop app's Ingest screen around the grid was not
  rendered (no harness for it).

## Findings

### 1. On a laptop, every tool is a narrow column with a long scroll

At 1440×900, each tool is a single column 800–980 px wide, and the rest of the window is empty. The forms
carry long explanations in the page itself: Geotag's "Stop trusting a fix after" has five lines under it,
"Matching" four. Geotag is **1,860 px tall** in a 900 px window; Preview changes and Write positions sit
below the fold, and the preview's results appear below them, further down still.

On the phone (390 px) a single column is right, and `check:layout` keeps it clean. On a laptop the same
column wastes half the screen and puts the results where nobody is looking.

### 2. The tab bar's inactive tabs fail contrast

As in Rollchrome: `.tab` uses `--text-disabled` (`#4a4a6a`), **2.2 : 1** on the bar. The step numbers
(`.tab__step`) use the same colour. The comment explains the intent (numbers dimmer than labels), which can
be kept with the labels at `--text-muted` (5.6 : 1) and the numbers at `--text-disabled`, since a number is
not the tab's name.

### 3. Home's Timeline card has no description

`Dashboard.vue`'s `DESCRIBED` has no entry for `/timeline`, so its card shows the name and an empty line,
the only one of nine. A one-line note ("Where you were, by day") fixes it.

### 4. The header's brand is not centred

"PHOTOTOOLS // ARCHIVE" sits at the top edge of the header (about 18 px from the top) while Sign in is a
60 px button. The brand should be vertically centred against it.

### 5. The status bar is in the display face

As in Rollchrome: "ZONE: ARCHIVE", the version and "USER: ANONYMOUS // 11:10:39" are Orbitron at small size.
The zone and user are information; they should read in `--font-label`.

### 6. Placeholders look like values

Placeholders are realistic examples ("Alexanderplatz", "52.521918", "/mnt/photos/tracks/track.gpx",
"Lisboa", "PENTAX17") in `--text-muted`, next to real values in `--text`. At a glance the fields look filled
in. The guideline is an example pattern ending in "…": "e.g. Alexanderplatz…".

### 7. The same failure in two colours

With no server, Geotag shows its error in amber and Timeline shows the same kind of error in red. One colour
per severity: red for "this did not work", amber for "this worked, but look".

### 8. On the phone, the tab bar hides that it scrolls

At 390 px the tab bar scrolls sideways with the next tab cut mid-word ("05 G") and nothing to say there is
more. A fade at the edge that has more, or scrolling the active tab into view, would say it.

### 9. The ingest grid shows passes as loudly as failures

Every row carries all three check chips, a green ✓ or a red ✗, at the same size and weight. In a 400-shot
card with a handful of failures, the failures do not stand out. A passing check could be quiet (dim, or no
chip at all) so a red chip is the only thing that catches the eye. The Pixels and Size columns are not
right-aligned or `tabular-nums`.

### 10. `check:layout` can screenshot a stale build

It serves `dist/` and does not build. Run alone, after a source change, it passes and screenshots the old
app: this review's first run showed a "RAW to JPEG" card for a screen RS-1 removed in November. The gate
list builds first, so the gates are sound; the script on its own is not. It should refuse a `dist/` older
than the sources, or build first.

## Proposed steps

| Step | What | Size |
|---|---|---|
| **UI-13** | **PhotoTools' chrome.** [Brief](briefs/UI-13.md). Findings 2–8 and 10: tab contrast, Timeline's note, the brand centred, the status bar's face, placeholders as patterns, one colour per severity, the phone's tab bar, and `check:layout` refusing a stale build. | Small |
| **UI-14** | **The tools on a laptop.** [Brief](briefs/UI-14.md). From 1200 px wide, each tool in two columns: the form on the left, the preview and results on the right, beside the form rather than below it. Long explanations become a one-line hint with the rest behind a "Why?" disclosure. The phone layout unchanged (`check:layout` at 390 still clean); a 1440×900 run added to it. | Medium |
| **UI-15** | **The ingest grid.** [Brief](briefs/UI-15.md). Passing checks quiet, failures loud; numeric columns aligned. `check:ingest`'s timing budgets unchanged. | Small |

## The owner's decisions (2026-11-29)

1. **The web app is used mostly in a laptop browser.** UI-14 matters; the phone keeps working as it does.
2. **Long explanations go behind a "Why?" link.** UI-14 does it, with a shared `FieldHint` component.

Briefs: [UI-13](briefs/UI-13.md), [UI-14](briefs/UI-14.md), [UI-15](briefs/UI-15.md). Order: UI-13, then UI-14
(both touch the web app's chrome and the shared views), with UI-15 independent of either.
