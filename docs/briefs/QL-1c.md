# `QL-1c` · Tungsten film is blue in daylight, unless an 85B is on the lens

> **Status:** briefed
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

*Written by the implementer.*

---

## Review

*Written by the architect.*
