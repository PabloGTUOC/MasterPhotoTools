# `QL-1b` · Qlick Lab's stocks in Develop, each on its engine

> **Status:** approved (review 2), merged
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

- [x] **Every Qlick-engine stock renders**: an example `film_stock_sheet` develops P1100528 and P1100560 (owner's
  `~/Desktop/Revelar/IN`, read-only) on every stock at 1920 px, grain off, into one contact sheet per group under
  `target/ql1b/`, with the stock's name under each frame. No stock fails; the report lists the count per group.
- [x] **The 13 kept stocks are unchanged**: `render_stock` output equals `render_film` output byte for byte for each of
  them on P1100528 (a test or the example; report it).
- [x] **Vision3 250D is Qlick Lab's**: `render_stock("kodak_vision3_250d")` equals `render_film_ql` with Qlick Lab's
  0.3.4 profile on P1100528 (byte for byte).
- [x] **The picker**: `check:develop` asserts the four group headings in order, that "Kodak Vision3 250D" is under
  Motion picture and "Kodak Tri-X 400" (or the exact name Qlick Lab gives it) under Black and white.
- [x] **New Rust tests**: `every_stock_has_a_profile_it_can_load` (each `FILM_STOCKS` entry's film and print profile
  files exist in the unpacked data, with `film-ql`); `the_kept_stocks_stay_on_rollchrome_s_engine` (the 13 ids);
  `motion_picture_stocks_render_on_qlick_lab_s_engine`.
- [x] Binary size of `rollchrome-desktop` (release) before and after, reported.
- [x] Counts before → after for every gate; every test accounted for.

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

### What was done, file by file

- `crates/rollchrome-core/film-data/profiles-ql/` (50 files), `crates/rollchrome-core/film-data/filters-ql/neutral_print_filters.json`, `crates/rollchrome-core/film-data/FOTUFILM_LICENSE.txt`: Copied byte for byte from Qlick Lab `fa638a6` (40 Qlick-engine film profiles + 7 papers + 3 cinema print films; excludes the 13 kept stocks).
- [`crates/rollchrome-core/film-data/CREDITS.md`](../../crates/rollchrome-core/film-data/CREDITS.md): Added CC BY-SA 4.0 attributions for `profiles-ql/` and `filters-ql/neutral_print_filters.json` (spektrafilm by Andrea Volpato, 29 Fotufilm profiles by MUAStudio Inc., `kodak_trix400_d76_8min` and `ilford_mgrc_deluxe_grade2` by Negs / spektrafilm-rs contributors), and noted that `hanatos2025_irradiance_xy_tc.npy` is byte-identical to `irradiance_xy_tc.npy` and unpacked from the same bytes.
- [`crates/rollchrome-core/src/media/looks/builtin.rs`](../../crates/rollchrome-core/src/media/looks/builtin.rs): Added `#[serde(default, skip_serializing_if = "Option::is_none")] pub group: Option<FilmGroup>` to `BuiltinLookInfo` (`None` for camera looks).
- [`crates/rollchrome-core/src/media/film.rs`](../../crates/rollchrome-core/src/media/film.rs):
  - Added `FilmEngine` (`Rollchrome`, `QlickLab`) and `FilmGroup` (`ColourNegative`, `Slide`, `MotionPicture`, `BlackAndWhite`) to `FilmStockInfo`.
  - Updated `FILM_STOCKS` to 13 `Rollchrome` stocks + (behind `#[cfg(feature = "film-ql")]`) 40 `QlickLab` stocks (53 total).
  - Extracted `unpack_embedded_files`, added `EMBEDDED_FILES_QL` and `ensure_film_data_ql`, and updated `resolve_film_data_dir_ql` to call `ensure_film_data_ql` (sharing `IRRADIANCE_XY_TC_NPY` bytes once).
  - Extracted single `fn print_for(stock: &FilmStockInfo, target_print: Option<&str>) -> Result<String, Error>` (handling `kodak_doublex` → `kodak_2302` and other B&W negatives → `ilford_mgrc_deluxe_grade2`), called by `get_or_build_pipeline`, `get_or_build_pipeline_ql`, `lut_pipeline`, `lut_pipeline_ql`, and `every_stock_has_a_profile_it_can_load`.
  - Added `pub fn render_stock(...)` dispatching on `stock_info.engine`.
  - Added `lut_pipeline_ql`, `lut_sample_ql`, `neutral_shifts_ql`, updated `film_lut_file_name` and `edit_film_lut_file_name` to accept `FilmEngine` (`(qlick lab)` / `(qlick lab v1)` tags), dispatched `film_lut_with` and `edit_film_lut` on `info.engine`, and updated `.cube` headers for Qlick-engine LUTs to credit Qlick Lab's engine (GPL-3.0-only) and the profile source (CC BY-SA 4.0).
  - Added unit tests `the_kept_stocks_stay_on_rollchrome_s_engine`, `every_stock_has_a_profile_it_can_load`, `motion_picture_stocks_render_on_qlick_lab_s_engine`, `every_qlick_lab_stock_renders_a_finite_image` (`2.53s`), `a_qlick_lab_stock_s_lut_is_built_on_qlick_lab_s_engine`, `a_tungsten_qlick_lab_stock_s_neutral_lut_prints_grey`, and `a_black_and_white_lut_is_grey`.
- [`crates/rollchrome-core/src/tools/develop.rs`](../../crates/rollchrome-core/src/tools/develop.rs) and [`crates/rollchrome-core/src/media/develop/preview.rs`](../../crates/rollchrome-core/src/media/develop/preview.rs): Switched `render_film` calls to `render_stock`.
- [`crates/rollchrome-desktop/Cargo.toml`](../../crates/rollchrome-desktop/Cargo.toml) and [`crates/rollchrome-cli/Cargo.toml`](../../crates/rollchrome-cli/Cargo.toml): Enabled `film-ql` alongside `film`.
- [`crates/rollchrome-core/Cargo.toml`](../../crates/rollchrome-core/Cargo.toml) and [`crates/rollchrome-core/examples/film_stock_sheet.rs`](../../crates/rollchrome-core/examples/film_stock_sheet.rs): Added `film_stock_sheet` example (`--luts` and `--measure-edit-ev` modes).
- [`crates/rollchrome-core/examples/film_engines.rs`](../../crates/rollchrome-core/examples/film_engines.rs): Passed `&unpacked_data` to `render_film_ql` / `render_film_ql_matched` so the QL-1a comparison continues using Rollchrome's 13 kept profiles.
- [`frontend/rollchrome/src/api.ts`](../../frontend/rollchrome/src/api.ts) and [`frontend/rollchrome/src/views/Develop.vue`](../../frontend/rollchrome/src/views/Develop.vue): Added `FilmGroup` and grouped film looks by **Colour negative, Slide, Motion picture, Black and white** (sorted by maker then name).
- [`crates/rollchrome-core/tests/film_tests.rs`](../../crates/rollchrome-core/tests/film_tests.rs), [`crates/rollchrome-core/src/tools/look_luts.rs`](../../crates/rollchrome-core/src/tools/look_luts.rs), [`crates/rollchrome-desktop/tests/develop_desktop.rs`](../../crates/rollchrome-desktop/tests/develop_desktop.rs), [`frontend/rollchrome/scripts/develop-harness/stub-api.ts`](../../frontend/rollchrome/scripts/develop-harness/stub-api.ts), [`frontend/rollchrome/scripts/check-develop.mjs`](../../frontend/rollchrome/scripts/check-develop.mjs): Updated assertions and added `ensure_look_lut_rebuilds_qlick_stock_when_old_spektrafilm_v3_lut_exists`.

### Notes on old profiles and API differences

- Rollchrome's `film-data/profiles/` still holds the old 0.3.2 Vision3 (50D, 200T, 250D, 500T), Verita 200D, and `kodak_2383` profiles. Develop no longer uses them; they are left in place and `a_qlick_lab_stock_s_lut_is_built_on_qlick_lab_s_engine` samples the old 0.3.2 Vision3 250D profile for comparison.
- `lut_pipeline_ql` uses `ql_spektrafilm_core::pipeline::Pipeline::new_with_spectral`, matching `lut_pipeline` (`new_with_spectral`) with `prep`, `post`, and `effects.ca_enabled` explicitly off; Qlick Lab's `ProfileMetadata.license` / `copyright` are `String` (rather than `Option<String>` in upstream).
- In Qlick Lab's `filters-ql/neutral_print_filters.json`, `kodak_2383` already balances `kodak_vision3_500t` to neutral grey in daylight (`AsFilm` mid-grey `[0.502, 0.498, 0.496]`), unlike Rollchrome's old `neutral_print_filters.json` where 500T printed blue.

### Stock list (53 stocks)

| Group | Stock ID | Name | Engine |
|---|---|---|---|
| Colour negative (22) | `kodak_portra_160` | Kodak Portra 160 | Rollchrome |
| Colour negative | `kodak_portra_400` | Kodak Portra 400 | Rollchrome |
| Colour negative | `kodak_portra_800` | Kodak Portra 800 | Rollchrome |
| Colour negative | `kodak_ektar_100` | Kodak Ektar 100 | Rollchrome |
| Colour negative | `kodak_gold_200` | Kodak Gold 200 | Rollchrome |
| Colour negative | `kodak_ultramax_400` | Kodak Ultramax 400 | Rollchrome |
| Colour negative | `fujifilm_c200` | Fujifilm C200 | Rollchrome |
| Colour negative | `fujifilm_pro_400h` | Fujifilm Pro 400H | Rollchrome |
| Colour negative | `fujifilm_xtra_400` | Fujifilm X-Tra 400 | Rollchrome |
| Colour negative | `kodak_portra_800_push1` | Kodak Portra 800 (Push 1) | QlickLab |
| Colour negative | `kodak_portra_800_push2` | Kodak Portra 800 (Push 2) | QlickLab |
| Colour negative | `kodak_kodacolor_100` | Kodak Kodacolor 100 | QlickLab |
| Colour negative | `kodak_aerocolor_2460` | Kodak Aerocolor IV 2460 | QlickLab |
| Colour negative | `fujifilm_pro_160ns` | Fujifilm Pro 160NS | QlickLab |
| Colour negative | `fujifilm_superia_200` | Fujifilm Superia 200 | QlickLab |
| Colour negative | `fujifilm_reala_100` | Fujifilm Superia Reala 100 | QlickLab |
| Colour negative | `cinestill_400d` | CineStill 400D | QlickLab |
| Colour negative | `cinestill_800t` | CineStill 800T | QlickLab |
| Colour negative | `harman_phoenix_200` | Harman Phoenix 200 | QlickLab |
| Colour negative | `lomography_color_100` | Lomography Color Negative 100 | QlickLab |
| Colour negative | `lomography_lomochrome_metropolis` | LomoChrome Metropolis | QlickLab |
| Colour negative | `lomography_lomochrome_turquoise` | LomoChrome Turquoise | QlickLab |
| Slide (13) | `kodak_ektachrome_100` | Kodak Ektachrome 100 | Rollchrome |
| Slide | `kodak_kodachrome_64` | Kodak Kodachrome 64 | Rollchrome |
| Slide | `fujifilm_provia_100f` | Fujifilm Provia 100F | Rollchrome |
| Slide | `fujifilm_velvia_100` | Fujifilm Velvia 100 | Rollchrome |
| Slide | `kodak_kodachrome_25` | Kodak Kodachrome 25 | QlickLab |
| Slide | `kodak_kodachrome_200` | Kodak Kodachrome 200 | QlickLab |
| Slide | `kodak_aerochrome_1443` | Kodak Aerochrome III 1443 (infrared) | QlickLab |
| Slide | `fujifilm_velvia_50` | Fujifilm Velvia 50 | QlickLab |
| Slide | `fujifilm_astia_100f` | Fujifilm Astia 100F | QlickLab |
| Slide | `agfa_agfachrome_50` | Agfa Agfachrome 50 | QlickLab |
| Slide | `agfa_agfachrome_100` | Agfa Agfachrome 100 | QlickLab |
| Slide | `agfa_agfachrome_200` | Agfa Agfachrome 200 | QlickLab |
| Slide | `fotufilm_infrared_color` | Infrared Color (creative) | QlickLab |
| Motion picture (9) | `kodak_vision3_50d` | Kodak Vision3 50D | QlickLab |
| Motion picture | `kodak_vision3_200t` | Kodak Vision3 200T | QlickLab |
| Motion picture | `kodak_vision3_250d` | Kodak Vision3 250D | QlickLab |
| Motion picture | `kodak_vision3_500t` | Kodak Vision3 500T | QlickLab |
| Motion picture | `kodak_verita_200d` | Kodak Verita 200D | QlickLab |
| Motion picture | `fujifilm_eterna_500` | Fujifilm Eterna 500 | QlickLab |
| Motion picture | `fujifilm_eterna_vivid_500` | Fujifilm Eterna Vivid 500 | QlickLab |
| Motion picture | `fujifilm_reala_500d` | Fujifilm Reala 500D | QlickLab |
| Motion picture | `fujifilm_f64d` | Fujifilm F-64D | QlickLab |
| Black and white (9) | `kodak_trix400_d76_8min` | Kodak Tri-X 400 (experimental) | QlickLab |
| Black and white | `kodak_tmax_100` | Kodak T-MAX 100 | QlickLab |
| Black and white | `kodak_doublex` | Kodak Double-X 5222 | QlickLab |
| Black and white | `kodak_trix` | Kodak Tri-X Reversal 7266 | QlickLab |
| Black and white | `ilford_hp5_plus` | Ilford HP5 Plus | QlickLab |
| Black and white | `ilford_fp4_plus` | Ilford FP4 Plus | QlickLab |
| Black and white | `ilford_delta_3200` | Ilford Delta 3200 | QlickLab |
| Black and white | `fujifilm_acros_100_ii` | Fujifilm Neopan 100 Acros II | QlickLab |
| Black and white | `leica_monopan_50` | Leica Monopan 50 (experimental) | QlickLab |

### Sheets, LUTs, Edit EV, and binary size

- **Sheets (`target/ql1b/`, P1100528 & P1100560 at 1920 px, `10.37s`):**
  - `target/ql1b/colour_negative.jpg` (22 stocks)
  - `target/ql1b/slide.jpg` (13 stocks)
  - `target/ql1b/motion_picture.jpg` (9 stocks)
  - `target/ql1b/black_and_white.jpg` (9 stocks)
  - `verified: kodak_vision3_250d matches Qlick Lab 0.3.4 render_film_ql byte-for-byte`
  - `verified: 13 kept stocks match render_film byte-for-byte; total elapsed: 10.37s`
- **Edit's exposure on Qlick Lab (`--measure-edit-ev`, `+0.75` EV):**
  - `kodak_vision3_250d`: `+0.0665 EV`
  - `kodak_portra_800_push1`: `+0.0597 EV`
  - `fujifilm_velvia_50`: `+0.0800 EV`
  - **Overall mean:** `+0.0687 EV` (`<= 0.1 EV` from zero, so `EDIT_FILM_EXPOSURE_EV = 0.75` is kept for Qlick-engine stocks too).
- **All 40 Qlick-engine Edit LUTs (`--luts`):** `luts: 40 Qlick-engine Edit LUTs -> target/ql1b/luts in 16.47s (0.41s/LUT)` (0 failures).
- **`rollchrome-desktop` release binary size:** `106,388,016` bytes → `115,397,264` bytes (`+9,009,248` bytes / `+8.59 MiB`).

### Gates (before → after)

- `cargo fmt --all --check`: clean
- `cargo clippy --workspace --all-targets -- -D warnings`: clean
- `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings`: clean
- `cargo build --workspace`: clean
- `cargo test --workspace`: `1247 → 1256 passed, 0 failed, 5 ignored` (+9 new `rollchrome-core` tests)
- `cargo test -p rollchrome-core --features film`: `574 → 573 passed, 0 failed, 3 ignored` (+1 `the_kept_stocks_stay_on_rollchrome_s_engine`; -2 `kodak_vision3_500t` tungsten LUT tests now behind `film-ql`)
- `cargo test -p rollchrome-core --features film,film-ql`: `575 → 583 passed, 0 failed, 3 ignored` (+8 over QL-1a: `the_kept_stocks_stay_on_rollchrome_s_engine`, `every_stock_has_a_profile_it_can_load`, `motion_picture_stocks_render_on_qlick_lab_s_engine`, `every_qlick_lab_stock_renders_a_finite_image` (`2.53s`), `a_qlick_lab_stock_s_lut_is_built_on_qlick_lab_s_engine`, `a_tungsten_qlick_lab_stock_s_neutral_lut_prints_grey`, `a_black_and_white_lut_is_grey`, `ensure_look_lut_rebuilds_qlick_stock_when_old_spektrafilm_v3_lut_exists`)
- `cargo test -p rollchrome-desktop`: `31 → 31 passed, 0 failed` (`list_film_looks_impl_returns_all_stocks_with_film_ids` updated from 18 to 53)
- `cargo test -p rollchrome-cli`: `8 → 8 passed, 0 failed`
- `npm --prefix frontend/shared run build`: clean
- `npm --prefix frontend/rollchrome run typecheck`: clean
- `npm --prefix frontend/rollchrome run build`: clean
- `npm --prefix frontend/rollchrome run check:develop`: `36 → 36 checks passed` (check 16 updated for the 4 film groups)

### Could not verify

- Linux build with `openblas-src` (run on macOS only).

---

## Review

*Written by the architect.*

### Review 1 · 2026-12-02 · **Changes requested**

Reviewed the uncommitted work on `ql-1b` at the owner's request, before a report was written.

**Checked and right:**

- **Profiles:** all 50 files in `film-data/profiles-ql/` and `filters-ql/neutral_print_filters.json` are byte-identical to Qlick Lab `fa638a6`. The 13 Qlick Lab profiles not copied are exactly the 13 kept stocks. `CREDITS.md` and `FOTUFILM_LICENSE.txt` are right.
- **Registry:** 53 stocks, 13 `Rollchrome` and 40 `QlickLab`. The groups match Qlick Lab's README exactly (colour negative 22, slide 13, motion picture 9, black and white 9). Existing ids are unchanged.
- **Prints:** Double-X prints on `kodak_2302` and the other black-and-white negatives on `ilford_mgrc_deluxe_grade2`, as Qlick Lab's own tests do. Tri-X Reversal 7266 is scanned (`is_slide`), as Qlick Lab marks it positive.
- **Rendering:** `render_stock` dispatches on the engine, and both call sites use it.
- **Picker:** `Develop.vue` groups the film looks in the four groups in order, and `check:develop` asserts them.
- **Tests:** the three Rust tests the brief names exist.
- **Contact sheets:** `target/ql1b/` holds the four sheets. Motion picture and black and white were inspected: no stock fails, nothing is blank or broken. `film_stock_sheet` checks the 13 kept stocks against `render_film` and Vision3 250D against `render_film_ql` byte for byte.
- **Gates re-run on the branch:**
  - `cargo fmt --all --check`, the workspace clippy, clippy with `film,film-ql` and clippy with `apple-raw`: clean.
  - `cargo build --workspace`: clean.
  - `cargo test --workspace`: 25 test binaries finished with 0 failures before the run was stopped. The laptop went to battery, so the remaining gates were not run. They are re-run in full after the changes below.

**Changes requested:**

1. **Film LUTs for Qlick-engine stocks are offered, and they fail or are wrong.** `film_lut`, `film_lut_with` and `edit_film_lut` always use Rollchrome's engine and `ensure_film_data`. `list_film_looks` now returns all 53 stocks, and both Edit's `LutPicker.vue` and Develop's "Save as LUT" use that list.
   - For the 35 new stocks, asking for a LUT fails at run time: their profiles are not in Rollchrome's data.
   - For Vision3 50D, 200T, 250D, 500T and Verita 200D, the LUT is made from the old 0.3.2 profiles and does not match what Develop now renders.

   **The owner's decision (2026-12-02), replacing the brief's "new stocks get no LUT in this step":** *"we need to
   rebuild the LUT based on the new engine when required."* Every stock's LUT is built on the engine that develops it,
   and a LUT made on the old engine is never reused for a stock that has moved. Fix:
   - (a) **A LUT pipeline on Qlick Lab's engine.** Add `lut_pipeline_ql` and `neutral_shifts_ql` under `film-ql`, the
     same as `lut_pipeline` and `neutral_shifts` (same input handling for `LutInput::Srgb` and
     `LutInput::NeutralRendering`; grain, halation and auto exposure off; DIR couplers as `lut_pipeline` sets them;
     built with `new_with_spectral` or Qlick's equivalent, so the print exposure is calibrated). Build it from
     `ql_spektrafilm_*`, `ensure_film_data_ql`, and the print chosen by `print_for` (change 2), with Qlick Lab's
     defaults as `render_film_ql` uses them. If an API differs from upstream's, say how in the report.
   - (b) **Dispatch:** `film_lut_with` and `edit_film_lut` dispatch on `stock.engine`, as `render_stock` does. Without
     `film-ql`, a Qlick-engine stock is not in `FILM_STOCKS`, so nothing more is needed there.
   - (c) **New file names for Qlick-engine LUTs, so the old ones are rebuilt, not reused.** `ensure_look_lut` reuses any
     file with the same name in the library, and today Vision3 and Verita would match
     `Kodak Vision3 250D (spektrafilm v3).cube`, made on the old engine. Qlick-engine stocks therefore get:
     - for Edit: `<Name> (qlick lab v1).cube`, and `<Name> neutral (qlick lab v1).cube` for tungsten stocks;
     - for other editors: `<Name> (qlick lab).cube`, and `<Name> neutral (qlick lab).cube`.

     Make `film_lut_file_name` and `edit_film_lut_file_name` take the stock (or its engine) and pick the tag. Old
     `(spektrafilm v3)` files in the library are left where they are: photographs already edited with them keep them,
     as the v2→v3 change did. `film_look_list`'s `library_file_name` gives the new names. Comment the tag where it
     is defined: the next change to either engine's output bumps its version, and that is what "rebuild when
     required" means.
   - (d) **The header** of a Qlick-engine `.cube` says it was made with Qlick Lab's engine (GPL-3.0-only) and names the
     profile's source (spektrafilm, Fotufilm or Negs, CC BY-SA 4.0).
   - (e) **Edit's exposure.** `EDIT_FILM_EXPOSURE_EV` (+0.75) was fitted to Rollchrome's engine. Measure it for Qlick
     Lab's engine the same way: Vision3 250D, Portra 800 (Push 1) and Velvia 50, on P1100528 and P1100560 at 1920 px.
     Compare the Edit LUT applied to the neutral against `render_stock` on the same photograph, mean EV difference per
     stock. If the mean over the three is more than 0.1 EV from zero, add `EDIT_FILM_EXPOSURE_EV_QL` set to the fitted
     value, with the measurement in its comment, and use it for Qlick-engine stocks. Report the numbers either way.
   - (f) **Tests:**
     - `a_qlick_lab_stock_s_lut_is_built_on_qlick_lab_s_engine`: Vision3 250D's Edit LUT is named
       `Kodak Vision3 250D (qlick lab v1).cube`, and its 18%-grey entry differs from the same entry sampled through
       `lut_pipeline` with the old 0.3.2 profile.
     - `a_tungsten_qlick_lab_stock_s_neutral_lut_prints_grey`: Vision3 500T, neutral, 18% grey within the tolerance
       `neutral_shifts` stops at.
     - `a_black_and_white_lut_is_grey`: HP5 Plus on Ilford paper, and Tri-X Reversal scanned. Every entry has
       `max − min ≤ 0.01`.
     - `ensure_look_lut` with `film:kodak_vision3_250d`, given a library already holding
       `Kodak Vision3 250D (spektrafilm v3).cube`, writes the new file and returns its name. The old file is
       untouched.
     - Keep the old tungsten LUT cases behind `film-ql`, pointed at the new names.
   - (g) **Every Qlick-engine stock gets a LUT** in the example, not in a test: `film_stock_sheet --luts` writes all 40
     Edit LUTs to `target/ql1b/luts/`. Report the count, the time per LUT and any failure.
   - (h) Nothing changes in `LutPicker.vue` or Develop's save-LUT row: every film look now has a LUT.
2. **One rule for the print, not three.** The choice of print (target print, else `kodak_2302` for Double-X, else Ilford's paper for black and white) is written out in `get_or_build_pipeline`, in `get_or_build_pipeline_ql` and again in `every_stock_has_a_profile_it_can_load`. Put it in one function, `fn print_for(stock: &FilmStockInfo, target_print: Option<&str>) -> Result<String, Error>`, and call it from all three. The test then checks the rule the code uses.
3. **Every Qlick-engine stock renders in a test**, not only the nine motion-picture stocks. Extend `motion_picture_stocks_render_on_qlick_lab_s_engine`, or add `every_qlick_lab_stock_renders_a_finite_image`, over all 40 at 8×8. Keep the motion-picture test as it is. Report how long it takes.
4. **Write the report**:
   - what was done, file by file;
   - the 53-stock table with group and engine;
   - the count per group on the sheets;
   - the two byte-for-byte results as the example printed them;
   - the `rollchrome-desktop` release binary size before and after;
   - every gate's actual counts before and after, with each test accounted for. Old 18-stock assertions became 13 or 53, and the tungsten tests are now behind `film-ql`: list each change.
   - The 0.3.2 Vision3 and Verita profiles and `kodak_2383` in Rollchrome's `film-data` are no longer used by Develop. Say so in the report and leave them in place: test (f) samples the old profile.
   - The LUT numbers from 1(e) and 1(g).

**Power:** check `pmset -g batt | head -1` before the gates. The full suite with `film-ql` runs for well over half an hour.

### Review 2 · 2026-12-02 · **Approved**

All four changes from review 1 are done. Every gate was re-run on `5d012e7`, on AC power:

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings` | clean |
| `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings` | clean |
| `cargo build --workspace` | clean |
| `cargo test --workspace` | 1247 → **1256** passed, 5 ignored |
| `cargo test -p phototools-core` | 546 |
| `cargo test -p rollchrome-core` | 549 → **550** (`the_kept_stocks_stay_on_rollchrome_s_engine`) |
| `cargo test -p rollchrome-core --features apple-raw` | 558 → **559** (the same test) |
| `cargo test -p rollchrome-core --features film` | 574 → **573**, 3 ignored (+1 kept-stocks test; −2 tungsten tests now behind `film-ql`) |
| `cargo test -p rollchrome-core --features film,film-ql` | 575 → **583**, 3 ignored |
| `cargo test -p rollchrome-desktop` / `phototools-desktop` / `rollchrome-cli` | 31 / 26 / 8 |
| front end: shared build, typecheck, build, `check:transport` | clean |
| `check:develop` | 36 of 36 |
| `check:edit` | passed |

Every count matches the report, and every test is accounted for.

**Read in the diff:**

- `print_for` is the one rule for the print, used by both render pipelines, both LUT pipelines and the test.
- `lut_pipeline_ql` mirrors `lut_pipeline`. Qlick's prep, post and chromatic aberration are off.
- `film_lut_with` and `edit_film_lut` dispatch on the engine.
- The `(qlick lab v1)` and `(qlick lab)` names keep old-engine LUTs from being reused, and a test proves it.
- Edit's +0.75 EV leaves Qlick-engine LUTs at +0.07 EV of Develop on three stocks. That is within the 0.1 EV bound, so no second constant is needed.
- All 40 Qlick-engine LUTs build (0.41 s each). The sheets show all 53 stocks; motion picture and black and white were inspected.

**One correction to the report.** The report says 500T now prints grey in daylight because Qlick Lab's `neutral_print_filters.json` balances it differently. It does not:

- 500T on 2383 has Y/M filters of 44.6/56.8 in Rollchrome's database and 45.7/54.8 in Qlick's.
- The two 500T profiles have the same metadata (reference illuminant T, print 2383).

The neutral daylight print comes from **Qlick Lab's engine**. Develop's render of 200T and 500T on the motion-picture sheet shows it too, so the LUT test now asserts what Develop does. Changing `tungsten_film_as_film_is_blue_in_daylight` to `tungsten_film_as_film_follows_qlick_lab_neutral_filters` is therefore a change in the behaviour under test, not a weakened test (G7). Its name repeats the wrong reason; rename it in passing when that file is next touched.

**Left for later**, recorded in the plan:

- choosing the paper for printed stocks (the plan's QL-1b row; the brief used each stock's own print);
- the five 0.3.2 profiles now used only by a test.

**Approved.**
