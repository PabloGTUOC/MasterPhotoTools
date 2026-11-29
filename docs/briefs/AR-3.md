# `AR-3` · The looks on Apple's picture: measure first

> **Status:** **approved**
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

### Changes (file by file)

- [`crates/rollchrome-core/src/media/develop/apple.rs`](../../crates/rollchrome-core/src/media/develop/apple.rs):
  - Added `develop_apple_linear(raw, options) -> Result<LinearProPhoto, Error>`: opens `CIRAWFilter`, resets orientation to sensor orientation (`1`) while carrying EXIF orientation in `LinearProPhoto.orientation`, sets `boostAmount(0.0)` and `boostShadowAmount(0.0)` (when supported), renders 32-bit float into `kCGColorSpaceExtendedLinearSRGB` (`kCIFormatRGBAf`) keeping values above `1.0`, and converts to linear ProPhoto via `colour::srgb_to_prophoto_matrix`.
  - Added `apple_s_linear_picture_has_the_file_s_size` and `apple_s_linear_picture_is_scene_referred`.
- [`crates/rollchrome-core/examples/look_sources.rs`](../../crates/rollchrome-core/examples/look_sources.rs) & [`crates/rollchrome-core/Cargo.toml`](../../crates/rollchrome-core/Cargo.toml):
  - Added macOS example (`required-features = ["apple-raw", "film"]`) developing all 12 `builtin:*` and 18 `film:*` looks (grain off, 1920 px long edge) from both sources (A: Rollchrome `develop_neutral_linear`; B: Apple `develop_apple_linear`), writing `<out>/<look>/<stem>_{A,B}.jpg` and 4-up upright comparison sheets `<out>/sheets/<look>.jpg`, and printing source-difference and per-look metrics.
- [`frontend/rollchrome/src/views/Develop.vue`](../../frontend/rollchrome/src/views/Develop.vue) & [`frontend/rollchrome/scripts/check-develop.mjs`](../../frontend/rollchrome/scripts/check-develop.mjs):
  - Updated `lookDisplayName` to return `"Neutral (Apple)"` for `null` / `"neutral"` and `"Neutral (Rollchrome)"` for `"neutral-rollchrome"`.
  - Updated existing unassigned-caption checks (`197`, `561`, `1006`) and added check 36 asserting `"Neutral (Apple)"` and `"Neutral (Rollchrome)"` filmstrip captions.
- [`CLAUDE.md`](../../CLAUDE.md) & [`docs/rollchrome/apple-raw-plan.md`](../rollchrome/apple-raw-plan.md):
  - Updated **Gates** counts (`1247`, `558`) and marked AR-3 done in the plan table.

### Deviations & Notes

- None. All 30 looks were run (no cut to 12+6 was needed).

### Run Times & Projection

- Initial 2-look timing probe (`--looks fujifilm-classic-chrome,kodak_portra_400` on 20 RW2s):
  - Source decode (A + B, 20 files): `29.02 s`
  - `builtin:fujifilm-classic-chrome`: `7.57 s`
  - `film:kodak_portra_400`: `22.16 s`
  - Projected total for 30 looks: `29.02 + 12 * 7.57 + 18 * 22.16 = 518.74 s` (~8.6 min, under the 20-minute limit).
- Full 30-look run (`target/ar3 --long-edge 1920 ~/Desktop/Revelar/IN/*.RW2`):
  - Source decode (20 files): `18.70 s`
  - 12 built-in looks: `7.06 s–8.03 s` each (`89.55 s` total)
  - 18 film looks: `20.10 s–22.96 s` each (`385.33 s` total)
  - Total wall time: `493.58 s` (~8.2 min).

### Source Difference & 30-Look Measurement Table (`~/Desktop/Revelar/IN`, 20 RW2s, 1920 px)

```text
sources (20 files, 18.70s): linear B-A mean_EV=-0.237, chroma_ratio_B/A=0.913 (244016640 px)
look                                time_s  dR/255  dG/255  dB/255   ev_B-A chroma_B/A
builtin:fujifilm-classic-chrome      7.44s   10.95   11.17   11.02   -0.275     1.069
builtin:fujifilm-eterna              7.45s   10.23   10.53   10.79   -0.257     1.074
builtin:fujifilm-pro-neg-high        7.15s   10.83   11.27   11.53   -0.274     1.078
builtin:fujifilm-pro-neg-std         8.00s   10.53   10.85   11.25   -0.263     1.082
builtin:fujifilm-provia              7.51s   10.74   11.21   11.41   -0.271     1.069
builtin:ricoh-bleach-bypass          7.49s   10.85   11.31   11.32   -0.286     1.023
builtin:ricoh-negative-film          8.03s    9.12    9.40    9.08   -0.290     1.008
builtin:ricoh-positive-film          7.06s    9.04    9.16    8.73   -0.344     0.998
builtin:ricoh-retro                  7.07s    8.35    8.07    6.88   -0.239     1.050
builtin:ricoh-standard               7.13s    8.85    8.88    8.58   -0.292     1.024
builtin:ricoh-vivid                  7.20s    9.16    9.34    8.96   -0.308     1.026
builtin:ricoh-cross-processing       7.62s   12.03   11.32    8.55   -0.316     1.030
film:kodak_portra_160               22.26s    4.55    4.08    4.22   -0.073     1.044
film:kodak_portra_400               21.66s    4.56    4.12    4.22   -0.074     1.040
film:kodak_portra_800               22.27s    4.55    4.05    4.05   -0.075     1.037
film:kodak_ektar_100                22.06s    4.68    4.22    4.20   -0.074     1.032
film:kodak_gold_200                 21.50s    4.57    4.12    4.11   -0.074     1.029
film:kodak_ultramax_400             21.39s    4.57    4.11    4.07   -0.076     1.035
film:kodak_ektachrome_100           20.14s    4.82    4.29    4.27   -0.079     1.045
film:kodak_kodachrome_64            20.33s    4.69    4.36    4.19   -0.078     1.039
film:kodak_vision3_50d              21.17s    4.83    4.24    4.22   -0.082     1.043
film:kodak_vision3_200t             20.85s    2.90    3.94    4.81   -0.076     0.984
film:kodak_vision3_250d             21.06s    4.81    4.12    4.10   -0.080     1.041
film:kodak_vision3_500t             20.90s    2.82    3.90    4.73   -0.076     0.980
film:kodak_verita_200d              21.15s    4.70    4.04    4.21   -0.079     1.044
film:fujifilm_c200                  22.38s    5.18    4.83    4.09   -0.085     1.033
film:fujifilm_pro_400h              21.49s    4.82    4.33    3.99   -0.080     1.046
film:fujifilm_xtra_400              22.96s    5.26    5.21    4.25   -0.090     1.031
film:fujifilm_provia_100f           20.10s    4.90    4.44    4.44   -0.081     1.033
film:fujifilm_velvia_100            21.38s    5.45    5.03    4.59   -0.084     1.031
```

### Side-by-Side Sheets (30 files under `target/ar3/sheets/`)

- `target/ar3/sheets/builtin-fujifilm-classic-chrome.jpg` (visually verified)
- `target/ar3/sheets/builtin-fujifilm-eterna.jpg`
- `target/ar3/sheets/builtin-fujifilm-pro-neg-high.jpg`
- `target/ar3/sheets/builtin-fujifilm-pro-neg-std.jpg`
- `target/ar3/sheets/builtin-fujifilm-provia.jpg`
- `target/ar3/sheets/builtin-ricoh-bleach-bypass.jpg`
- `target/ar3/sheets/builtin-ricoh-cross-processing.jpg`
- `target/ar3/sheets/builtin-ricoh-negative-film.jpg`
- `target/ar3/sheets/builtin-ricoh-positive-film.jpg`
- `target/ar3/sheets/builtin-ricoh-retro.jpg`
- `target/ar3/sheets/builtin-ricoh-standard.jpg`
- `target/ar3/sheets/builtin-ricoh-vivid.jpg`
- `target/ar3/sheets/film-fujifilm_c200.jpg`
- `target/ar3/sheets/film-fujifilm_pro_400h.jpg`
- `target/ar3/sheets/film-fujifilm_provia_100f.jpg`
- `target/ar3/sheets/film-fujifilm_velvia_100.jpg`
- `target/ar3/sheets/film-fujifilm_xtra_400.jpg`
- `target/ar3/sheets/film-kodak_ektachrome_100.jpg`
- `target/ar3/sheets/film-kodak_ektar_100.jpg`
- `target/ar3/sheets/film-kodak_gold_200.jpg`
- `target/ar3/sheets/film-kodak_kodachrome_64.jpg`
- `target/ar3/sheets/film-kodak_portra_160.jpg`
- `target/ar3/sheets/film-kodak_portra_400.jpg`
- `target/ar3/sheets/film-kodak_portra_800.jpg`
- `target/ar3/sheets/film-kodak_ultramax_400.jpg`
- `target/ar3/sheets/film-kodak_verita_200d.jpg`
- `target/ar3/sheets/film-kodak_vision3_200t.jpg`
- `target/ar3/sheets/film-kodak_vision3_250d.jpg`
- `target/ar3/sheets/film-kodak_vision3_500t.jpg`
- `target/ar3/sheets/film-kodak_vision3_50d.jpg`

### Gate Outputs (Before → After)

- `cargo fmt --all --check`: exited 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exited 0
- `cargo clippy -p rollchrome-core --features apple-raw,film --all-targets -- -D warnings`: exited 0
- `cargo test --workspace`: `1245 → 1247 passed, 5 ignored`
- `cargo test -p rollchrome-core --features apple-raw`: `556 → 558 passed`
- `cargo test -p rollchrome-core --features film`: `574 → 574 passed, 3 ignored`
- `npm --prefix frontend/shared run build`: exited 0 (`tsc`)
- `npm --prefix frontend/rollchrome run typecheck`: exited 0 (`vue-tsc --build --force`)
- `npm --prefix frontend/rollchrome run build`: exited 0 (`vite build`, `built in 725ms`)
- `npm --prefix frontend/rollchrome run check:develop`: `35 → 36 checks verified successfully`

---

## Review

*Written by the architect.*

### Review 1 · **Changes requested** (2026-11-29)

**Checked:** the diff (`main...ar-3`, 8 files, within the brief); `develop_apple_linear` as briefed; the three
existing `check:develop` assertions that expected "None" now expect "Neutral (Apple)", which is the behaviour
the owner asked for, not a weakening. The run, the table and the 30 sheets are as asked, with no recommendation.

**One change, so the owner judges colour and not brightness.** The source line shows Apple's scene-linear
picture **0.237 EV darker** than Rollchrome's on the same files (Apple's baseline exposure differs from
Rollchrome's), and every LUT look's B is 0.24–0.34 EV darker as a result (film looks −0.08 EV, their simulation
absorbs most of it). Side by side, the sheets mostly show that B is darker, which is not the question.

1. Add **B, matched**: Apple's linear picture scaled per file by `2^(mean_EV(A_source) − mean_EV(B_source))`
   (the per-file version of the 0.237 EV in the source line), so the two sources start equally bright. Keep the
   unmatched B images and numbers as they are, labelled as such.
2. Make the sheets **A above B-matched**, labelled "B: … (Apple, matched)", and print a second table with the
   three numbers for A ↔ B-matched.
3. Report the per-file offsets (min, median, max) and the new run time. Images at 1920 px as before; battery
   rule as before.

### Report 2

- [`crates/rollchrome-core/examples/look_sources.rs`](../../crates/rollchrome-core/examples/look_sources.rs):
  - Added per-file exposure matching (`linear_b_matched` scaled by `2^(mean_EV(A_source) - mean_EV(B_source))`), writing `<stem>_B_matched.jpg` alongside `<stem>_A.jpg` and `<stem>_B.jpg`.
  - Updated all 30 sheets under `target/ar3/sheets/` to show **A above B-matched** labelled `A: <stem> (ROLLCHROME)` and `B: <stem> (APPLE, MATCHED)` (visually verified on `target/ar3/sheets/builtin-fujifilm-classic-chrome.jpg`).
  - Kept all unmatched results (`Table 1`) and added `Table 2: A <-> B-matched`.
- **Per-file match offsets (`A - B` EV):** `min=+0.157, median=+0.223, max=+0.475`
  - `P1100528: +0.237`, `P1100532: +0.157`, `P1100535: +0.177`, `P1100536: +0.180`, `P1100539: +0.310`, `P1100550: +0.351`, `P1100554: +0.203`, `P1100555: +0.248`, `P1100556: +0.276`, `P1100558: +0.296`, `P1100560: +0.475`, `P1100599: +0.219`, `P1100601: +0.212`, `P1100602: +0.229`, `P1100603: +0.223`, `P1100604: +0.182`, `P1100605: +0.229`, `P1100606: +0.176`, `P1100607: +0.195`, `P1100608: +0.223`
- **Run time (all 30 looks × A, B, B-matched on 20 RW2s at 1920 px):**
  - Source decode: `20.22 s` (`linear B-A mean_EV=-0.237, chroma_ratio_B/A=0.913`)
  - 12 built-in looks: `11.57 s–13.85 s` each (`149.29 s` total)
  - 18 film looks: `31.63 s–36.18 s` each (`603.64 s` total)
  - Total wall time: `773.15 s` (~12.9 min).

#### Table 2: `A <-> B-matched`

```text
look                                time_s  dR/255  dG/255  dB/255  ev_Bm-A chroma_Bm/A
builtin:fujifilm-classic-chrome     11.57s    5.49    4.88    5.64   -0.032     1.056
builtin:fujifilm-eterna             11.84s    5.14    4.70    5.85   -0.035     1.081
builtin:fujifilm-pro-neg-high       12.30s    5.55    4.90    6.17   -0.031     1.077
builtin:fujifilm-pro-neg-std        12.42s    5.39    4.80    6.13   -0.035     1.084
builtin:fujifilm-provia             13.10s    5.75    4.91    6.18   -0.034     1.068
builtin:ricoh-bleach-bypass         12.37s    4.79    4.79    5.28   -0.013     1.033
builtin:ricoh-negative-film         12.70s    4.72    4.02    4.37   +0.007     1.037
builtin:ricoh-positive-film         11.86s    4.62    4.00    4.10   +0.012     1.053
builtin:ricoh-retro                 11.90s    3.91    3.62    3.80   -0.010     1.030
builtin:ricoh-standard              11.98s    4.56    3.90    4.47   +0.005     1.071
builtin:ricoh-vivid                 13.40s    4.84    4.10    4.85   +0.005     1.071
builtin:ricoh-cross-processing      13.85s    6.12    4.85    5.28   +0.001     1.013
film:kodak_portra_160               35.82s    4.55    4.08    4.22   -0.073     1.044
film:kodak_portra_400               34.93s    4.56    4.12    4.22   -0.074     1.040
film:kodak_portra_800               33.69s    4.55    4.05    4.05   -0.075     1.037
film:kodak_ektar_100                34.31s    4.68    4.22    4.20   -0.074     1.032
film:kodak_gold_200                 33.61s    4.57    4.12    4.11   -0.074     1.029
film:kodak_ultramax_400             33.30s    4.57    4.11    4.07   -0.076     1.035
film:kodak_ektachrome_100           31.67s    4.82    4.29    4.27   -0.079     1.045
film:kodak_kodachrome_64            31.82s    4.69    4.36    4.19   -0.078     1.039
film:kodak_vision3_50d              32.92s    4.83    4.24    4.22   -0.082     1.043
film:kodak_vision3_200t             32.62s    2.90    3.94    4.81   -0.076     0.984
film:kodak_vision3_250d             32.96s    4.81    4.12    4.10   -0.080     1.041
film:kodak_vision3_500t             32.92s    2.82    3.90    4.73   -0.076     0.980
film:kodak_verita_200d              33.20s    4.70    4.04    4.21   -0.079     1.044
film:fujifilm_c200                  35.08s    5.18    4.83    4.09   -0.085     1.033
film:fujifilm_pro_400h              33.62s    4.82    4.33    3.99   -0.080     1.046
film:fujifilm_xtra_400              36.18s    5.26    5.21    4.25   -0.090     1.031
film:fujifilm_provia_100f           31.63s    4.90    4.44    4.44   -0.081     1.033
film:fujifilm_velvia_100            33.38s    5.45    5.03    4.59   -0.084     1.031
```

- **Gates after final edit:**
  - `cargo fmt --all --check`: exited 0
  - `cargo clippy -p rollchrome-core --features apple-raw,film --all-targets -- -D warnings`: exited 0

### Review 2 · **Approved** (2026-11-29)

`9601f64` adds the exposure-matched source as asked; the built-in looks now start within −0.035 to +0.012 EV of
each other, so the sheets show colour and detail rather than brightness. The film looks' numbers are the same
matched or not because Develop meters every photograph for a film look (`media/film.rs`): a constant scale on
the input cancels. That is expected, not a fault. fmt and clippy (`apple-raw,film`) clean; only the example
changed since Review 1, whose gates (workspace 1247, `apple-raw` 558, film 574, `check:develop` 36) stand.

**The decision is the owner's**, from `target/ar3/sheets/`: per look, or for all looks, whether the looks should
start from Apple's picture (B) or Rollchrome's (A).
