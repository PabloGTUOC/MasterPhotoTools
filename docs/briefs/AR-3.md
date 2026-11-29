# `AR-3` · The looks on Apple's picture: measure first

> **Status:** briefed
> **Plan:** [`docs/rollchrome/apple-raw-plan.md`](../rollchrome/apple-raw-plan.md), step `AR-3` · **Branch:** `ar-3`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules**, **Gates**. `AGENTS.md`.
- `docs/rollchrome/apple-raw-plan.md`, and the Brief and Reviews of `docs/briefs/AR-1.md` and `AR-2.md`.
- `crates/rollchrome-core/src/tools/develop.rs`: `develop_one` (how the LUT looks and the film looks are made),
  `resolve_look`.
- `crates/rollchrome-core/src/media/develop/apple.rs`.
- `crates/rollchrome-core/src/media/film.rs`: `render_film` (takes **scene-linear** ProPhoto).
- `frontend/rollchrome/src/views/Develop.vue`: `lookDisplayName` (line ~625).

### Goal

Since AR-2, **the owner confirmed Rollchrome's "Neutral (Apple)" finally looks like their RAWs in Quick Look and
Photomator.** The looks do not use it yet. The 12 built-in looks and any library LUT are applied to
Rollchrome's own development through the base curve; the 18 film simulations take Rollchrome's scene-linear
data. So a look still starts from Rollchrome's colour, demosaic, lens correction and noise reduction, not
Apple's.

Core Image can give Apple's development **before its tone curve**: with `boostAmount` at 0 the picture stays
scene-referred. Feeding that to the same LUT and film paths would give every look Apple's colour and detail
while keeping each look's own tone and character. **Whether that is better is partly the owner's taste**, and
refitting 30 looks blindly would be expensive. So this step **measures and shows**; it changes no look. The
owner then decides from numbers and side-by-side images.

It also ships one small fix the owner asked for: the filmstrip's caption says "None" for a photograph on the
default neutral, while the picker says "Neutral (Apple)".

### Change

**1. Apple's scene-linear picture, `media/develop/apple.rs`** (same `cfg` as the module):
`pub fn develop_apple_linear(raw: &[u8], options: &AppleOptions) -> Result<LinearProPhoto, Error>`. Like
`develop_apple`, in sensor orientation with the file's orientation carried, but with `setBoostAmount(0.0)`
(and `boostShadowAmount` 0 if the property is supported), rendered as 32-bit float in an **extended linear**
colour space (`kCGColorSpaceExtendedLinearSRGB` or a wider extended linear one), and converted to linear
ProPhoto with the matrices `media::develop::colour` already has. Values above 1.0 are kept. Comment why
(AR-3: the looks expect scene-referred input). It is used by the example below only; nothing in Develop calls it
yet.

**2. The measuring example, `crates/rollchrome-core/examples/look_sources.rs`** (macOS, features `apple-raw` and
`film`): `look_sources <out dir> [--long-edge 1920] <raw files...>`. For every look (the 12 `builtin:*` and the
18 `film:*`, grain off), develop each RAW twice at 1920 px long edge:
- **A, today:** exactly what `develop_one` does now;
- **B, Apple source:** the same look, the same exposure, with `develop_apple_linear`'s output in place of
  Rollchrome's linear data (for LUT looks, through the base curve as today; for film looks, into `render_film`).

Write `<out>/<look>/<stem>_A.jpg` and `_B.jpg`, and per look a **side-by-side sheet**
`<out>/sheets/<look>.jpg`: four photographs (P1100528, P1100556, P1100560, P1100606), A above B, labelled.
Print, per look over all files: mean absolute difference A↔B per channel (/255), mean luminance shift B−A in
EV, and chroma ratio B/A (mean of max−min channel). Also print, once, the mean EV and chroma difference between
Rollchrome's linear data and `develop_apple_linear`'s on the same files, so a look that moves can be traced to
its source.

**3. The caption, `frontend/rollchrome/src/views/Develop.vue`:** `lookDisplayName` returns **"Neutral (Apple)"**
for no look or `neutral`, and **"Neutral (Rollchrome)"** for `neutral-rollchrome`; "Skip" as today. Add a
`check:develop` assertion: an unassigned photograph's filmstrip caption reads "Neutral (Apple)".

### Do not touch

- How any look is made in Develop, Edit or Batch: A stays the shipped behaviour.
- The LUT files, the built-in looks' tables, the film stocks, `develop_apple`, the calibrations.

### Acceptance

- [ ] `look_sources` run on the owner's 20 RW2s (`~/Desktop/Revelar/IN`, read-only) at 1920 px: the table
  (30 looks × the three numbers), the source-difference line, and the 30 sheets, listed in the report with
  their paths under `target/ar3/`.
- [ ] Before running it, show the time for one look on the 20 files and the projected total; **if the total is
  over 20 minutes, run the 12 built-in looks and 6 film looks** (the report names which) and say so.
- [ ] New tests (macOS + `apple-raw`): `apple_s_linear_picture_is_scene_referred` (twice the exposure gives
  about twice the values, within 10%, below clipping); `apple_s_linear_picture_has_the_file_s_size`.
- [ ] `check:develop` 35 → **36**, the caption asserted.
- [ ] Counts before → after for every gate below; every test accounted for.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw,film --all-targets -- -D warnings
cargo test --workspace                                # 1245 → 1247 (5 ignored)
cargo test -p rollchrome-core --features apple-raw    # 556 → 558
cargo test -p rollchrome-core --features film         # 574, unchanged
npm --prefix frontend/shared run build
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:develop    # 36
```

**Battery and compute:** before any run longer than a minute, `pmset -g batt | head -1`; on battery and below
20%, stop and ask. Write images at 1920 px; never full size.

### Report back

In **Report** below: what you did; anything that deviates, and why; every gate's actual output; the table, the
source line and the sheet paths; the run times; anything you could not verify. **Make no recommendation about
which source is better**: the owner looks at the sheets and decides. Do not tick the acceptance boxes above; the
review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect.*
