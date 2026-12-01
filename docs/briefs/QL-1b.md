# `QL-1b` · Qlick Lab's stocks in Develop, each on its engine

> **Status:** briefed
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-1b` · **Branch:** `ql-1b`,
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
- `docs/rollchrome/qlick-lab-plan.md`, and `docs/briefs/QL-1a.md` in full (Brief, both Reports, both Reviews): QL-1a
  built `render_film_ql` behind `film-ql` and showed that Qlick Lab's engine renders Rollchrome's stocks differently,
  so **each stock stays on the engine that made the look the owner chose**.
- `crates/rollchrome-core/src/media/film.rs`: `FilmStockInfo`, `FILM_STOCKS`, `render_film`, `render_film_ql`.
- The two call sites of `render_film`: `tools/develop.rs` (`develop_one`, ~line 787) and
  `media/develop/preview.rs` (~line 219). `resolve_look`'s `film:` branch (~line 596).
- `crates/rollchrome-desktop/src/commands/develop.rs` `list_film_looks_impl`, and `frontend/rollchrome/src/views/Develop.vue`
  (the film picker: `kodakFilmLooks`, `fujifilmFilmLooks`).
- Qlick Lab at the pinned commit `fa638a6`: `data/profiles/`, `README.md` ("Film stocks and papers" lists the stocks
  and their groups), `LICENSES.md`.

### Goal

The owner's decisions (plan, 2026-12-01): **Rollchrome's simulations stay for the 13 stocks it keeps; Vision3 and the
cinematic stocks come from Qlick Lab; every Qlick Lab stock and paper Rollchrome lacks is added.** QL-1a showed one
engine cannot give both looks, so a stock carries **which engine** renders it:

- **Rollchrome's engine, Rollchrome's profiles (13, unchanged):** Fujifilm C200, Pro 400H, Provia 100F, Velvia 100,
  X-Tra 400; Kodak Ektachrome 100, Ektar 100, Gold 200, Kodachrome 64, Portra 160, Portra 400, Portra 800,
  Ultramax 400.
- **Qlick Lab's engine, Qlick Lab's 0.3.4 profiles, Qlick Lab's defaults (`render_film_ql`, not `_matched`):** every
  other film in Qlick Lab's `data/profiles` at `fa638a6`. That includes the five Rollchrome has today and gives up
  (Vision3 50D, 200T, 250D, 500T, Verita 200D: same ids, new engine) and about 35 new ones. Its papers and cinema print
  films are used as their films' prints.

### Change

**1. The profiles.** Copy from Qlick Lab `fa638a6` into `crates/rollchrome-core/film-data/profiles-ql/` every profile a
Qlick-engine stock or its print needs (films, papers, cinema prints), byte for byte, plus whatever data Qlick Lab's
engine needs that Rollchrome's `film-data` lacks (QL-1a copied `hanatos2025_irradiance_xy_tc.npy` at run time: ship it
properly instead). They are CC BY-SA 4.0: list each source in `film-data/CREDITS.md`. `ensure_film_data` unpacks them
as it unpacks the rest. Measure the size added to the binary and report it.

**2. The registry, `media/film.rs`.** `FilmStockInfo` gains
`pub engine: FilmEngine` (`Rollchrome` / `QlickLab`) and `pub group: FilmGroup` (`ColourNegative`, `Slide`,
`MotionPicture`, `BlackAndWhite`, as Qlick Lab's README groups them). `FILM_STOCKS` lists all stocks: the 13 kept on
`Rollchrome`, the rest on `QlickLab`, names as Qlick Lab's README writes them ("Kodak Vision3 250D"). Ids for new
stocks are Qlick Lab's profile file names (`kodak_trix`, `cinestill_800t`); existing ids do not change, so saved choices
keep working.

**3. Rendering.** `pub fn render_stock(...)`, same signature as `render_film`, dispatching on the stock's `engine` to
`render_film` or `render_film_ql`. **Both call sites** (`develop_one`, the preview) call `render_stock`. Black-and-white
stocks print on Qlick Lab's black-and-white paper as Qlick Lab does; slides are scanned as both engines do today.

**4. Features.** `film-ql` is enabled wherever `film` is today: `rollchrome-desktop` and `rollchrome-cli`.
Qlick-engine stocks are listed only when `film-ql` is compiled; `cargo test -p rollchrome-core --features film` (no
`film-ql`) keeps working and lists the 13 kept stocks only.

**5. Listing and picker.** `list_film_looks_impl` returns each stock's `group` (add the field to `BuiltinLookInfo` or
a new type, as fits). In `Develop.vue`, the film picker groups by **Colour negative, Slide, Motion picture, Black and
white** (in that order, each sorted by maker then name), replacing the Kodak / Fujifilm split for film looks. The
built-in looks' grouping is unchanged.

**6. CLI and automation:** wherever film stocks are listed or validated (`resolve_look`, `automation`, the CLI), the new
ids are accepted.

### Do not touch

- `render_film` and the 13 kept stocks' profiles: their pictures must not change (acceptance 2).
- Edit, Batch and Edit's film LUTs (DV-6): Edit is frozen. New stocks get no LUT in this step; say so in the report.
- The neutral, the Apple engine, the looks.

### Acceptance

- [ ] **Every Qlick-engine stock renders**: an example `film_stock_sheet` develops P1100528 and P1100560 (owner's
  `~/Desktop/Revelar/IN`, read-only) on every stock at 1920 px, grain off, into one contact sheet per group under
  `target/ql1b/`, with the stock's name under each frame. No stock fails; the report lists the count per group.
- [ ] **The 13 kept stocks are unchanged**: `render_stock` output equals `render_film` output byte for byte for each of
  them on P1100528 (a test or the example; report it).
- [ ] **Vision3 250D is Qlick Lab's**: `render_stock("kodak_vision3_250d")` equals `render_film_ql` with Qlick Lab's
  0.3.4 profile on P1100528 (byte for byte).
- [ ] **The picker**: `check:develop` asserts the four group headings in order, that "Kodak Vision3 250D" is under
  Motion picture and "Kodak Tri-X 400" (or the exact name Qlick Lab gives it) under Black and white.
- [ ] **New Rust tests**: `every_stock_has_a_profile_it_can_load` (each `FILM_STOCKS` entry's film and print profile
  files exist in the unpacked data, with `film-ql`); `the_kept_stocks_stay_on_rollchrome_s_engine` (the 13 ids);
  `motion_picture_stocks_render_on_qlick_lab_s_engine`.
- [ ] Binary size of `rollchrome-desktop` (release) before and after, reported.
- [ ] Counts before → after for every gate; every test accounted for.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace                                # 1247 → ? (5 ignored)
cargo test -p rollchrome-core --features film         # 574 → ? (3 ignored)
cargo test -p rollchrome-core --features film,film-ql # 575 → ? (3 ignored)
cargo test -p rollchrome-desktop                      # 31 → ?
cargo test -p rollchrome-cli                          # 8 → ?
npm --prefix frontend/shared run build
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:develop    # 36 → more
```

**Battery and compute:** before any run longer than a minute, `pmset -g batt | head -1`; on battery and below 20%, stop
and ask. Images at 1920 px only; the contact sheets use two photographs, not twenty.

### Report back

In **Report** below: what you did, file by file; the stock list with group and engine; anything that deviates, and why;
every gate's actual output; the sheet paths; the size added; anything you could not verify. Do not tick the acceptance
boxes above; the review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect.*
