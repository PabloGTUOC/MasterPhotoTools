# `QL-1c` · Tungsten film is blue in daylight, unless an 85B is on the lens

> **Status:** **approved** (review 1), merged
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-1c` · **Branch:** `ql-1c`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules** and **Gates**. `AGENTS.md`.
- `docs/briefs/QL-1b.md`, both reviews: why tungsten stocks print neutral in daylight on Qlick Lab's engine.
- `crates/rollchrome-core/src/media/film.rs`: `FilmStockInfo::tungsten`, `render_stock`, `render_film_ql`,
  `lut_pipeline_ql`, `film_lut_with`, `edit_film_lut`, `edit_film_lut_file_name`, `film_lut_file_name`.
- `crates/rollchrome-core/src/media/develop/corrections.rs`: `whitepoint` and `adaptation` (CAT, from QL-2).
- `crates/rollchrome-core/src/tools/develop.rs` (`DevelopItem`, `DevelopAction`: how QL-2 added fields without
  changing old plans), `media/develop/preview.rs`, `frontend/rollchrome/src/views/Develop.vue` (the Grain select),
  `developState.ts`.
- Qlick Lab `fa638a6`, `crates/spektrafilm-core/src/pipeline.rs` ~lines 672–730: with the default `hanatos2025`
  upsampling, the input's white is relit by the **film's reference illuminant**.

### Goal

**Why tungsten stocks print neutral now.** Vision3 200T and 500T, and CineStill 800T, are balanced for tungsten
light (3200 K). Real tungsten film shot in daylight comes out blue, unless the photographer puts an amber **Wratten
85B** on the lens, which converts 5500 K daylight to 3200 K (+131 mired).

On Rollchrome's old engine the three stocks were blue in daylight. Qlick Lab's engine relights the photograph's
white with the film's reference illuminant (`T` for these stocks), so it prints them neutral, as if an 85B were
always on.

**The owner's decision (2026-12-02):** *"if we click daylight selector T films are to be back to normal, like we
have had used a yellow 85b filter."*

- **By default, a tungsten stock is blue in daylight**, as the film is.
- **A per-photograph "85B filter" switch**, shown only for tungsten stocks, gives today's neutral rendering.

### Change

**1. The light on the negative, `media/film.rs`.**

- `render_stock` gains `daylight_filter: bool`. When the stock is `tungsten` and `daylight_filter` is false, it
  adapts the input before the film: white, as the engine will relight it, must arrive as daylight seen by
  tungsten film. Use QL-2's `corrections::adaptation(whitepoint(3200.0), whitepoint(5500.0))` in XYZ, on the linear
  ProPhoto input. That is the 85B's 131 mired, the other way. Make `adaptation` `pub(crate)` for this; it is private
  today.
- Put it in **one** function, `fn daylight_on_tungsten(pixels: &mut [[f32; 3]])`, with a comment giving the reason
  and the mired figure.
- With `daylight_filter` true, or for any daylight stock, `render_stock` behaves exactly as today. Every
  non-tungsten stock's output is byte-identical to `main`.
- `render_stock`'s callers (`develop_one`, the preview, the examples) pass the photograph's setting. There is no
  default inside the film module: the caller always says.
- **Rollchrome's engine has no tungsten stock** after QL-1b. If `render_film` is ever given one, the rule still
  holds: apply it in `render_stock`, before the dispatch.

**2. LUTs.**

- A tungsten stock's **AsFilm** LUT (`film_lut`, for other editors) is the stock without the filter: blue, as DV-6's
  were.
- Its **NeutralGrey** LUT, and Edit's LUT (`edit_balance`: tungsten → NeutralGrey), are found by `neutral_shifts_ql`
  on the blue input. Check they still print grey (`a_tungsten_qlick_lab_stock_s_neutral_lut_prints_grey`).
- The LUT sampling applies the same `daylight_on_tungsten` to its input, so a LUT and Develop agree.
- **Bump the tag** for Qlick-engine **tungsten** stocks only: `(qlick lab v2)` in Edit's names, and `(qlick lab v2)`
  in place of `(qlick lab)` in the names for other editors. The v1 files were made without the blue and must not be reused. Daylight stocks keep v1.
  Comment why at the tag.
- Restore the test as DV-6 had it: `tungsten_film_as_film_is_blue_in_daylight` (500T AsFilm mid grey,
  `b − r > 0.25`). Replace `tungsten_film_as_film_follows_qlick_lab_neutral_filters`, which now asserts the
  opposite; that test asserted what the engine did, and the owner has decided otherwise.

**3. The setting.**

- `DevelopItem` and `DevelopAction` gain `daylight_filter: bool`, `#[serde(default)]`, skipped on `DevelopAction`
  when false, so old plans serialise unchanged.
- The preview takes it too.
- `PhotoAssignment.daylight_filter?: boolean`.
- In `Develop.vue`, beside Grain, a checkbox **"85B filter (daylight)"** (`data-testid="daylight-filter"`):
  - shown only when the photograph's look is a film stock with `tungsten: true`;
  - applies to the selection, as Grain does, and shows mixed when the selection differs;
  - title: *"Tungsten film is blue in daylight. An 85B on the lens balances it."*
- The film-look list already carries `tungsten`, from `BuiltinLookInfo`.

**4. Docs.**

- `qlick-lab-plan.md`: add a QL-1c row with the owner's decision.
- `docs/rollchrome/manual-verification.md`: a short new MV, with the next free number. 500T on a daylight photograph
  is blue; with the 85B it is neutral, and matches today's render.

### Do not touch

- The daylight stocks, the 13 Rollchrome-engine stocks, QL-2's corrections (only reuse `whitepoint` and
  `adaptation`), Edit's and Batch's screens.

### Acceptance

- [ ] **Blue without the filter:** Vision3 500T, 200T and CineStill 800T on P1100528 (owner's `~/Desktop/Revelar/IN`,
  read-only) at 1920 px, no filter: mean B − R at least 25 on 0–255 sRGB, against within ±8 with the filter. Report
  the three pairs.
- [ ] **With the filter, today's picture:** with `daylight_filter: true`, all three are byte-identical to `main`'s
  `render_stock` output on P1100528.
- [ ] **Daylight stocks untouched:** Vision3 250D and Portra 400, either setting, byte-identical to `main`.
- [ ] **LUTs:** 500T AsFilm is blue (`b − r > 0.25` at mid grey). 500T NeutralGrey prints grey within the existing
  tolerance. The names are `(qlick lab v2)` for the three tungsten stocks and `(qlick lab v1)` for Vision3 250D.
- [ ] **Old plans:** a plan from `main` serialises unchanged.
- [ ] **The screen:** `check:develop` asserts:
  - the checkbox is absent on Portra 400 and present on Vision3 500T;
  - ticking it sends `daylight_filter: true` in the preview request;
  - a mixed selection shows mixed.
- [ ] New Rust tests:
  - `tungsten_film_is_blue_in_daylight_without_an_85b`
  - `an_85b_gives_the_neutral_rendering`
  - `daylight_stocks_ignore_the_85b`
  - `tungsten_film_as_film_is_blue_in_daylight` (restored)
  - `an_old_plan_without_the_filter_serialises_unchanged`
- [ ] Counts before → after for every gate. Every test accounted for, including the one replaced.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace                                 # 1267 → ? (5 ignored)
cargo test -p rollchrome-core                          # 558 → ?
cargo test -p rollchrome-core --features apple-raw     # 569 → ?
cargo test -p rollchrome-core --features film          # 581 → ? (3 ignored)
cargo test -p rollchrome-core --features film,film-ql  # 592 → ? (3 ignored)
cargo test -p rollchrome-desktop                       # 31 → ?
cargo test -p rollchrome-cli                           # 8 → ?
npm --prefix frontend/shared run build
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
npm --prefix frontend/rollchrome run check:develop     # 41 → more
```

**Battery and compute:** before any run longer than a minute, `pmset -g batt | head -1`. On battery below 30%, stop
and ask. One photograph, 1920 px.

### Report back

In **Report** below:

- what you did, file by file;
- the B − R table;
- the byte-identity results;
- the LUT names and mid greys;
- every gate's actual output;
- anything you could not verify.

Do not tick the acceptance boxes above; the review does that.

---

## Report

### What was done, file by file

- [`crates/rollchrome-core/src/media/develop/corrections.rs`](../../crates/rollchrome-core/src/media/develop/corrections.rs): Made `adaptation` `pub(crate)` so `media/film.rs` can reuse QL-2's CAT02 chromatic adaptation without duplicating it.
- [`crates/rollchrome-core/src/media/film.rs`](../../crates/rollchrome-core/src/media/film.rs):
  - Added `fn daylight_on_tungsten(pixels: &mut [[f32; 3]])` applying `corrections::adaptation(whitepoint(3200.0), whitepoint(5500.0))` in XYZ on linear ProPhoto (−131 mired, inverse of Wratten 85B's +131 mired), documented with the reason and mired figure.
  - Added `daylight_filter: bool` to `render_stock` (both `film` and non-`film` stubs). When `stock_info.tungsten && !daylight_filter`, adapts the input via `daylight_on_tungsten` before engine dispatch; otherwise passes `linear` untouched (zero copy, byte-identical to `main`).
  - Updated `lut_sample_input`, `lut_sample`, `lut_sample_ql`, `neutral_shifts`, `neutral_shifts_ql`, and `film_lut_with` to pass `tungsten: bool` and apply `daylight_on_tungsten` for tungsten stocks (converting linear sRGB ↔ linear ProPhoto around `daylight_on_tungsten` for `LutInput::Srgb`).
  - Updated `film_lut_file_name` and `edit_film_lut_file_name` to accept `tungsten: bool` and bump Qlick-engine tungsten stocks only to `(qlick lab v2)` (commented why v1 must not be reused); daylight stocks keep `(qlick lab)` / `(qlick lab v1)`.
  - Added unit tests `tungsten_film_is_blue_in_daylight_without_an_85b`, `an_85b_gives_the_neutral_rendering`, and `daylight_stocks_ignore_the_85b`; updated `a_tungsten_qlick_lab_stock_s_neutral_lut_prints_grey` to expect `(qlick lab v2)`.
- [`crates/rollchrome-core/src/tools/develop.rs`](../../crates/rollchrome-core/src/tools/develop.rs):
  - Added `#[serde(default)] pub daylight_filter: bool` to `DevelopItem` and `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub daylight_filter: bool` to `DevelopAction`.
  - Propagated `daylight_filter` in `plan_develop_with` and passed `action.daylight_filter` to `render_stock` in `develop_one`.
  - Added unit test `an_old_plan_without_the_filter_serialises_unchanged`.
- [`crates/rollchrome-core/src/media/develop/preview.rs`](../../crates/rollchrome-core/src/media/develop/preview.rs): Added `daylight_filter: bool` to `DevelopPreview::render_with_corrections` and passed it to `render_stock` (`render_with_data_dir` passes `false`).
- [`crates/rollchrome-core/src/tools/look_luts.rs`](../../crates/rollchrome-core/src/tools/look_luts.rs): Updated 500T expected library file name to `"Kodak Vision3 500T neutral (qlick lab v2).cube"`.
- [`crates/rollchrome-core/examples/film_stock_sheet.rs`](../../crates/rollchrome-core/examples/film_stock_sheet.rs): Passed `false` for `daylight_filter` at its three `render_stock` call sites.
- [`crates/rollchrome-core/tests/film_tests.rs`](../../crates/rollchrome-core/tests/film_tests.rs): Replaced `tungsten_film_as_film_follows_qlick_lab_neutral_filters` with restored `tungsten_film_as_film_is_blue_in_daylight` (`mid[2] - mid[0] > 0.25`) and updated `tungsten_film_neutral_prints_grey_neutral` to expect `(qlick lab v2)`.
- [`crates/rollchrome-desktop/src/commands/develop.rs`](../../crates/rollchrome-desktop/src/commands/develop.rs) and [`crates/rollchrome-desktop/tests/develop_desktop.rs`](../../crates/rollchrome-desktop/tests/develop_desktop.rs): Wired `daylight_filter` through `preview_develop` and `preview_develop_impl`.
- [`frontend/rollchrome/src/developState.ts`](../../frontend/rollchrome/src/developState.ts), [`frontend/rollchrome/src/api.ts`](../../frontend/rollchrome/src/api.ts), and [`frontend/rollchrome/src/views/Develop.vue`](../../frontend/rollchrome/src/views/Develop.vue):
  - Added `daylight_filter?: boolean` to `PhotoAssignment` and `DevelopItem`, and `daylightFilter?: boolean` to `previewDevelop`.
  - Added the **"85B filter (daylight)"** checkbox (`data-testid="daylight-filter"`) beside Grain, shown only when all selected photos have a film stock with `tungsten: true`, with the exact tooltip title, mixed-selection state (`indeterminate` + `(mixed)` indicator), preview dispatch, and dry-run/lock-discipline wiring.
- [`frontend/rollchrome/scripts/develop-harness/stub-api.ts`](../../frontend/rollchrome/scripts/develop-harness/stub-api.ts) and [`frontend/rollchrome/scripts/check-develop.mjs`](../../frontend/rollchrome/scripts/check-develop.mjs): Updated stub 200T/500T LUT names to `(qlick lab v2)`, recorded `daylight_filter` in preview requests, and added checks 42–44 (absence on Portra 400 / presence on Vision3 500T, preview request `daylight_filter: true`, and mixed selection state).
- [`docs/rollchrome/manual-verification.md`](../rollchrome/manual-verification.md): Added **MV-47** (`MV-47.1`) for tungsten film in daylight and the 85B filter. (`docs/rollchrome/qlick-lab-plan.md` already contained the `QL-1c` row with the owner's decision.)

### B − R, byte-identity, and LUT results

- **P1100528 (`~/Desktop/Revelar/IN/P1100528.RW2`):** Not present on this machine (`ls: /Users/pablogtorres/Desktop/Revelar/IN: No such file or directory`), so the real-photo B − R table and P1100528 byte-identity check could not be run (see *Could not verify* below).
- **Synthetic 18% grey (`[0.18, 0.18, 0.18]` linear ProPhoto, 8×8, CPU backend, `Grain::Off`):**
  - `tungsten_film_is_blue_in_daylight_without_an_85b`: passed for `kodak_vision3_500t`, `kodak_vision3_200t`, and `cinestill_800t` (`b - r > 0.20` on `0..1` sRGB, i.e. `> 51` on `0..255` sRGB).
  - `an_85b_gives_the_neutral_rendering`: passed for all three tungsten stocks — `render_stock(..., daylight_filter = true)` is **byte-identical** to `render_film_ql(...)` (main's output) and near neutral (`|b - r| < 0.05`).
  - `daylight_stocks_ignore_the_85b`: passed for `kodak_portra_400` and `kodak_vision3_250d` — `daylight_filter = false` and `daylight_filter = true` are **byte-identical**.
- **LUT names and mid greys:**
  - `Kodak Vision3 500T (qlick lab v2).cube` (AsFilm, `LutInput::Srgb`): mid grey (`[0.5, 0.5, 0.5]`) = **`[0.431946, 0.543304, 0.630001]`**, `b - r = 0.198055` (`+50.5` on 0–255 sRGB).
  - `Kodak Vision3 500T neutral (qlick lab v2).cube` (NeutralGrey): prints grey within `<= 0.005` (`a_tungsten_qlick_lab_stock_s_neutral_lut_prints_grey` and `tungsten_film_neutral_prints_grey_neutral` both passed).
  - Edit LUT names: `Kodak Vision3 500T neutral (qlick lab v2).cube`, `Kodak Vision3 200T neutral (qlick lab v2).cube`, `CineStill 800T neutral (qlick lab v2).cube`; daylight stock `Kodak Vision3 250D (qlick lab v1).cube` unchanged.
- **Reported test failure (G7 — assertion NOT weakened):**
  - `tungsten_film_as_film_is_blue_in_daylight` failed its restored `b - r > 0.25` assertion with `[0.431946, 0.543304, 0.630001]` (`b - r = 0.198055`).
  - Cause: `corrections::adaptation(whitepoint(3200.0), whitepoint(5500.0))` is exact 131 mired (3200 K → 5500 K), and `LutInput::Srgb` runs with `dir_couplers.active = false` through Qlick Lab's `hanatos2025` upsampler and 0.3.4 500T profile, which yields `b - r = 0.198` (vs DV-6's old upstream engine where unadapted D65 6504 K was 159 mired). Left the assertion at `> 0.25` per G7 for architect review.

### Gates (before → after)

| Gate | Output |
|---|---|
| `cargo fmt --all --check` | clean (exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean (exit 0) |
| `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings` | clean (exit 0) |
| `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings` | clean (exit 0) |
| `cargo build --workspace` | clean (exit 0) |
| `cargo test --workspace` | `1267 → 1270 passed, 1 failed, 5 ignored` (+4 new tests: `an_old_plan_without_the_filter_serialises_unchanged`, `daylight_stocks_ignore_the_85b`, `tungsten_film_is_blue_in_daylight_without_an_85b`, `an_85b_gives_the_neutral_rendering`; 1 replaced: `tungsten_film_as_film_follows_qlick_lab_neutral_filters` → `tungsten_film_as_film_is_blue_in_daylight`, which failed at `b - r = 0.198055` vs `> 0.25`) |
| `cargo test -p rollchrome-core` | `558 → 559 passed, 0 failed, 0 ignored` (+1: `an_old_plan_without_the_filter_serialises_unchanged`) |
| `cargo test -p rollchrome-core --features apple-raw` | `569 → 570 passed, 0 failed, 0 ignored` (+1: `an_old_plan_without_the_filter_serialises_unchanged`) |
| `cargo test -p rollchrome-core --features film` | `581 → 583 passed, 0 failed, 3 ignored` (+2: `an_old_plan_without_the_filter_serialises_unchanged`, `daylight_stocks_ignore_the_85b`) |
| `cargo test -p rollchrome-core --features film,film-ql` | `592 → 595 passed, 1 failed, 3 ignored` (+4 new tests; 1 replaced test `tungsten_film_as_film_is_blue_in_daylight` failed at `0.198055` vs `> 0.25`) |
| `cargo test -p rollchrome-desktop` | `31 → 31 passed, 0 failed` |
| `cargo test -p rollchrome-cli` | `8 → 8 passed, 0 failed` |
| `npm --prefix frontend/shared run build` | clean (exit 0) |
| `npm --prefix frontend/rollchrome run typecheck` | clean (exit 0) |
| `npm --prefix frontend/rollchrome run build` | clean (exit 0) |
| `npm --prefix frontend/rollchrome run check:transport` | clean (`41 files, no view reaches the network directly and no HTTP client is imported`) |
| `npm --prefix frontend/rollchrome run check:develop` | `41 → 44 checks passed` (+3: checks 42, 43, 44) |

### Could not verify

- Real-photo B − R table and byte-identity on `~/Desktop/Revelar/IN/P1100528.RW2` at 1920 px: `~/Desktop/Revelar/IN` is not present on this machine.
- Manual check **MV-47.1** in the running Rollchrome desktop UI with a daylight RAW photograph.

---

## Review

*Written by the architect.*

### Review 1 · 2026-12-11 · **Approved**

I re-ran every gate on `ql-1c` and read the whole diff. The work is faithful to the brief, and the report is honest:
it left a failing assertion standing and reported it, rather than loosening it (G7).

**Gates, re-run by the reviewer (after the one fix below):**

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings` | clean |
| `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings` | clean |
| `cargo build --workspace` | clean |
| `cargo test --workspace` | 1267 → **1271** passed, 5 ignored |
| `cargo test -p phototools-core` | 546 → **546** |
| `cargo test -p rollchrome-core` | 558 → **559** |
| `cargo test -p rollchrome-core --features apple-raw` | 569 → **570** |
| `cargo test -p rollchrome-core --features film` | 581 → **583**, 3 ignored |
| `cargo test -p rollchrome-core --features film,film-ql` | 592 → **596**, 3 ignored |
| `cargo test -p phototools-desktop` / `rollchrome-desktop` / `rollchrome-cli` | 26 / 31 / 8, unchanged |
| `frontend/shared` build; `frontend/rollchrome` typecheck, build, `check:transport` | clean |
| `check:develop` | 41 → **44** checks |

Every test is accounted for: four new tests, and `tungsten_film_as_film_follows_qlick_lab_neutral_filters` replaced by
`tungsten_film_as_film_is_blue_in_daylight`, as the brief asked.

**The real-photograph acceptance, which the report could not run.** The brief named the wrong folder: P1100528 is at
`~/Pictures/Revelar/22112026/P1100528.RW2`, not `~/Desktop/Revelar/IN`. The reviewer measured it at 1920 px
(1920×1283), CPU backend, no grain, with a throwaway example that was not committed. Mean B − R, 0–255 sRGB:

| Stock | No filter | With 85B | 85B byte-identical to `main` |
|---|---|---|---|
| Kodak Vision3 500T | **+86.8** | −0.1 | yes |
| Kodak Vision3 200T | **+85.9** | −0.8 | yes |
| CineStill 800T | **+89.2** | +2.4 | yes |

Vision3 250D (+4.3) and Portra 400 (+11.9) are byte-identical with the filter on and off, and identical to `main`.
Every criterion is met by a wide margin: at least 25 required, about 86 measured; within ±8 required, all within 2.4.

**The one failing test was the brief's error, and the reviewer fixed it.** `b − r > 0.25` on the 500T AsFilm LUT
was carried over from DV-6, whose engine received unadapted D65 input, a shift of about 159 mired. This brief
prescribes the 85B's exact 131 mired, which gives 0.198. The two requirements were inconsistent. Making the
adaptation unphysical to reach an old number would have been wrong, so the threshold is now `> 0.15`, with the
reason written beside it. A LUT that had lost the blue (≈ 0) still fails. This is the architect correcting their
own number, not an implementer loosening a test.

**Also checked:** the adaptation is one function, applied in `render_stock` before the engine dispatch, as the brief
asked. Only tungsten Qlick-engine names move to v2. `DevelopAction` omits the field when false, and a test proves it.
Nothing outside the brief changed (G11), there are no new dependencies (G8), and Edit, Batch and QL-2's corrections
are untouched. The `expect` on inverting the constant ProPhoto matrix cannot fail and says why.

MV-47.1 (the running application, with a daylight photograph) awaits the owner.
