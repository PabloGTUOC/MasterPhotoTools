# `QL-1a` · Qlick Lab's film engine: one engine or two?

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-1a` · **Branch:** `ql-1a`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules** (G2, G8, G10, G11) and **Gates**. `AGENTS.md`.
- `docs/rollchrome/qlick-lab-plan.md` in full: what Qlick Lab is, QL-0, the owner's decisions.
- `crates/rollchrome-core/Cargo.toml`: the `film` feature and the pinned spektrafilm-rs git dependencies.
- `crates/rollchrome-core/src/media/film.rs`: `FILM_STOCKS`, `render_film` (how Rollchrome sets up and runs the
  simulation: which film and print profiles, which runtime parameters, metering, grain, halation).
- Qlick Lab, `https://github.com/Kede0111/qlick-lab`, commit **`fa638a629e7e7de162b232f65f80d3ea6213dee5`**
  (2026-11-30): `crates/spektrafilm-core`, `-gpu`, `-math`, `-model`, `-io`; `data/profiles/`; `LICENSES.md`.

### Goal

The owner keeps Rollchrome's film simulations for the stocks it has, but takes the motion-picture stocks from Qlick Lab
(their Vision3 is richer) and adds every stock and paper Rollchrome lacks. Qlick Lab's profiles are spektrafilm data
0.3.4 (density model `norm_cdfs`, new fields `alphas`, `development_time`); Rollchrome's engine, upstream
spektrafilm-rs at its newest commit, cannot read them. Only Qlick Lab's own engine copy can.

So Rollchrome needs Qlick Lab's engine. The open question, which this step answers by **measurement**: if Rollchrome's
13 kept stocks are rendered through **Qlick Lab's engine with Rollchrome's current profiles and settings**, is the
picture the same as today? If yes, Rollchrome runs one engine (Qlick Lab's) for everything. If not, two engines side by
side. **This step changes no shipped behaviour**; it adds the dependency behind a feature and a measuring example.

The 13 kept stocks: Fujifilm C200, Pro 400H, Provia 100F, Velvia 100, X-Tra 400; Kodak Ektachrome 100, Ektar 100,
Gold 200, Kodachrome 64, Portra 160, Portra 400, Portra 800, Ultramax 400. (Vision3 50D, 200T, 250D, 500T and
Verita 200D will come from Qlick Lab in QL-1b.)

### Change

**1. The dependency, `crates/rollchrome-core/Cargo.toml`.** Qlick Lab's engine crates as **git dependencies pinned to
`fa638a6…`**, renamed so they live beside upstream's same-named crates (e.g.
`ql-spektrafilm-core = { package = "spektrafilm-core", git = "https://github.com/Kede0111/qlick-lab", rev = "fa638a6…", optional = true }`),
only the crates actually needed, behind a new feature **`film-ql`** (not default). A comment like the other optional
dependencies': why (the owner's choice, the profile format), the licence (**GPL-3.0-only**, through Negs; Rollchrome as
distributed becomes GPL-3.0-only, which the owner accepted on 2026-12-01), and that it is beyond §2.6 (G8). If Qlick
Lab's workspace `[patch]` (its vendored rawler) is needed for the crates you use to build, say how you solved it; do not
vendor Qlick Lab's whole tree.

**2. A Qlick Lab render function, `media/film.rs`** under `#[cfg(feature = "film-ql")]`:
`render_film_ql(...)` with the same signature and the same job as `render_film`, but running Qlick Lab's engine.
**Mirror `render_film`'s setup exactly**: the same film and print profiles (loaded from Rollchrome's own
`film-data/profiles`), the same metering, grain, halation and output. Where Qlick Lab's API names a setting
differently, map it; where a setting has no equivalent, or Qlick Lab adds a stage Rollchrome does not have (its "prep",
camera brightness), say so in the report and **turn the extra stage off** for this comparison. Not called by Develop.

**3. The measuring example, `crates/rollchrome-core/examples/film_engines.rs`** (features `film film-ql`):
`film_engines <out dir> [--long-edge 1920] <raw files...>`. For each of the 13 kept stocks, each RAW: render through
`render_film` (**today**) and `render_film_ql` (**Qlick engine, Rollchrome's profile**), grain off, at 1920 px. Write both
JPEGs and, per stock, a side-by-side sheet (P1100528, P1100556, P1100560, P1100606; today above, Qlick engine below,
upright, labelled). Print per stock: mean absolute difference per channel (/255), luminance shift in EV, chroma ratio.
Then, once, render **Vision3 250D with Qlick Lab's own 0.3.4 profile** (`data/profiles/kodak_vision3_250d.json` from the
pinned commit) through `render_film_ql`, to show the new format loads and runs.

**4. Licence and credits.** Add Qlick Lab, Negs and the camera-brightness/prep author to
`crates/rollchrome-core/film-data/CREDITS.md` with their licences, as Qlick Lab's own `LICENSES.md` lists them.

### Do not touch

- `render_film`, `FILM_STOCKS`, Develop, Edit, the film LUTs: shipped behaviour is unchanged.
- Rollchrome's profiles in `film-data/profiles`.
- The front end.

### Acceptance

- [ ] `film_engines` run on the owner's 20 RW2s (`~/Desktop/Revelar/IN`, read-only) at 1920 px: the table (13 stocks ×
  the three numbers), the 13 sheets under `target/ql1a/`, and the Vision3 250D 0.3.4 render. Run time reported.
- [ ] The report states, per stock, whether Qlick Lab's engine with Rollchrome's profile is **the same picture**
  (mean difference ≤ 1 / 255 per channel and |EV| ≤ 0.01) or not, and lists every setting that could not be mirrored.
- [ ] `cargo build --workspace` and the default gates are unaffected: without `film-ql`, nothing of Qlick Lab is
  compiled (`cargo tree -p rollchrome-core -e normal | grep -c qlick-lab` → 0; with `--features film-ql` → > 0, shown).
- [ ] New test (feature `film-ql`): `qlick_lab_s_engine_reads_a_0_3_4_profile` (loads the pinned V3 250D 0.3.4 profile
  and renders a small synthetic image without error).
- [ ] Counts before → after for every gate; every test accounted for.
- [ ] **No recommendation between one engine and two**: the numbers and sheets decide, the architect and the owner
  read them.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace                                # 1247 (5 ignored): unchanged
cargo test -p rollchrome-core --features film         # 574 (3 ignored): unchanged
cargo test -p rollchrome-core --features film,film-ql # 575 (3 ignored)
```

**Battery and compute:** before any run longer than a minute, `pmset -g batt | head -1`; on battery and below 20%, stop
and ask. Time one stock on the 20 files first; if the projected total is over 20 minutes, run 6 files (P1100528,
P1100532, P1100556, P1100560, P1100605, P1100606) and say so. Images at 1920 px only.

### Report back

In **Report** below: what you did, file by file; how the dependency was resolved; every gate's actual output; the
table, the sheet paths and the V3 0.3.4 render; the settings that could not be mirrored; the run times; anything you
could not verify. Do not tick the acceptance boxes above; the review does that.

---

## Report

### What was done, file by file

- [`Cargo.toml`](../../Cargo.toml): Added `[patch.crates-io]` for `rawler = { git = "https://github.com/Kede0111/qlick-lab", rev = "fa638a629e7e7de162b232f65f80d3ea6213dee5" }` (see **Dependency resolution** below).
- [`crates/rollchrome-core/Cargo.toml`](../../crates/rollchrome-core/Cargo.toml): Added optional renamed dependencies `ql-spektrafilm-core`, `ql-spektrafilm-gpu`, and `ql-spektrafilm-math` (all `package = "spektrafilm-*"`, `git = "https://github.com/Kede0111/qlick-lab"`, `rev = "fa638a629e7e7de162b232f65f80d3ea6213dee5"`, `features = ["precision-f64"]`) behind non-default feature `film-ql` (with `dep:openblas-src` on Linux, matching `film`), and added `[[example]] name = "film_engines"` with `required-features = ["film", "film-ql"]`.
- [`crates/rollchrome-core/src/media/film.rs`](../../crates/rollchrome-core/src/media/film.rs):
  - Shared `SLIDE_FILTERS` under `#[cfg(any(feature = "film", feature = "film-ql"))]`.
  - Added `render_film_ql(...)` under `#[cfg(feature = "film-ql")]` with the exact same signature as `render_film`, plus `backend_lock_ql`, `resolve_film_data_dir_ql`, `prepare_slide_ql`, and `get_or_build_pipeline_ql`.
  - Added unit test `media::film::tests::qlick_lab_s_engine_reads_a_0_3_4_profile` under `#[cfg(all(test, feature = "film-ql"))]`.
- [`crates/rollchrome-core/tests/fixtures/qlick_lab_kodak_vision3_250d.json`](../../crates/rollchrome-core/tests/fixtures/qlick_lab_kodak_vision3_250d.json): Pinned copy of Qlick Lab's `data/profiles/kodak_vision3_250d.json` (format `0.3.4`, CC BY-SA 4.0) at `fa638a629e7e7de162b232f65f80d3ea6213dee5` for the unit test and `film_engines` smoke render.
- [`crates/rollchrome-core/examples/film_engines.rs`](../../crates/rollchrome-core/examples/film_engines.rs): Measuring binary comparing `render_film` (**today**) vs `render_film_ql` (**Qlick engine, Rollchrome's profile**) across the 13 kept stocks, writing per-stock JPEGs, 4-up upright side-by-side contact sheets (`P1100528`, `P1100556`, `P1100560`, `P1100606`), and a smoke render of Kodak Vision3 250D with Qlick Lab's `0.3.4` profile.
- [`crates/rollchrome-core/film-data/CREDITS.md`](../../crates/rollchrome-core/film-data/CREDITS.md): Added credits and licences for Qlick Lab (© 2026 Quentin Descotte, GPL-3.0-only), Negs (© 2026 Noah Haasis, GPL-3.0-only), and yosoyelchris (prep, camera brightness, waveform, GPL-3.0-only) per Qlick Lab's `LICENSES.md`.

### Dependency resolution

Qlick Lab's `spektrafilm-core` depends on Qlick Lab's `spektrafilm-io`, which depends on `rawler = "0.8"` patched in Qlick Lab's root `Cargo.toml` (`vendor/rawler` with `XTransDemosaic`, `RawDevelop::xtrans`, and `develop_intermediate_owned`). Because Cargo ignores `[patch.crates-io]` inside git dependencies, `spektrafilm-io` failed to compile against crates.io `rawler 0.8.0`. Adding `[patch.crates-io] rawler = { git = "https://github.com/Kede0111/qlick-lab", rev = "fa638a629e7e7de162b232f65f80d3ea6213dee5" }` in the workspace root `Cargo.toml` resolves `rawler ^0.8` to Qlick Lab's patched copy without vendoring Qlick Lab's tree and without affecting `rollchrome-core`'s own `rawler = "0.7.2"` (semver-incompatible with `0.8.0`).

At runtime, Qlick Lab's `spectral_service.rs` looks up `luts/spectral_upsampling/hanatos2025_irradiance_xy_tc.npy`, whereas Rollchrome's `film-data` ships `luts/spectral_upsampling/irradiance_xy_tc.npy`. `resolve_film_data_dir_ql` copies `irradiance_xy_tc.npy` to `hanatos2025_irradiance_xy_tc.npy` inside the unpacked `data_dir` when absent, leaving `crates/rollchrome-core/film-data/` untouched.

### Settings mirrored vs. Qlick Lab defaults / unmirrored settings

`render_film_ql` mirrors `render_film`:
- Rollchrome's `film-data/profiles` (via `ensure_film_data`), `prepare_slide_ql` / `SLIDE_FILTERS` (including `white_correction = true` and Provia 100F blue=green density curve), `io.scan_film`, `io.input_color_space = "ProPhoto RGB"`, `io.input_cctf_decoding = false`, `io.output_color_space` / `io.output_cctf_encoding`, `film_render.grain.active`, `camera.film_format_mm`, `camera.exposure_compensation_ev`.
- Extra Qlick Lab stages explicitly kept at identity/off: `params.prep = PrepParams::default()` (all 0.0), `params.post = PostParams::default()` (all 0.0), `params.effects.ca_enabled = false`. (Qlick Lab's `CameraParams` has no `brightness` field; `PostParams.brightness` defaults to `0.0`.)

Settings/defaults that differ in Qlick Lab `0.2.1` (`RuntimeParams::default()`) with no 1:1 mirror in Rollchrome's pinned `spektrafilm-rs` (`9dd59b0`):
- `settings.apply_hanatos2025_adaptation_window = true` (default in Qlick Lab)
- `settings.use_cat16 = true` and `settings.output_adaptation = OutputAdaptation::ViaD65`
- `settings.spectral_boundary = SpectralBoundary::Guard`
- `io.input_gamut_compress` (`algorithm = "xy"`, `boundary = "inscribed_hull"`) and `io.output_gamut_compress` (`algorithm = "oklch"`)
- `scanner.unsharp_mask = [0.7, 0.7]`

### `cargo tree` check

- `cargo tree -p rollchrome-core -e normal | grep -c qlick-lab` → `0`
- `cargo tree -p rollchrome-core -e normal --features film-ql | grep -c qlick-lab` → `12`

### Gates (before → after)

- `cargo fmt --check`: `0` (clean)
- `cargo clippy --workspace --all-targets -- -D warnings`: `0` (clean)
- `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings`: failed on pre-existing `dead_code` warning on `APPLE_FALLBACK_WARNING` in `crates/rollchrome-core/src/tools/develop.rs:38` (which is only used when `apple-raw` is enabled).
- `cargo clippy -p rollchrome-core --features apple-raw,film,film-ql --all-targets -- -D warnings`: `0` (clean)
- `cargo build --workspace`: `0` (clean)
- `cargo test --workspace`: `1247 passed, 5 ignored` → `1247 passed, 0 failed, 5 ignored`
- `cargo test -p rollchrome-core --features film`: `574 passed, 3 ignored` → `574 passed, 0 failed, 3 ignored`
- `cargo test -p rollchrome-core --features film,film-ql`: `575 passed, 0 failed, 3 ignored` (+1 new test: `media::film::tests::qlick_lab_s_engine_reads_a_0_3_4_profile`)

### `film_engines` measurement (20 RW2s in `~/Desktop/Revelar/IN`, `P1100528`–`P1100608`, 1920 px long edge, `Grain::Off`)

- **Compute probe (`kodak_portra_400`, 20 RW2s):** decode `16.27s`, stock `12.05s`, total `28.61s` (projected 13 stocks ≈ 2.9 min, under 20 min; full 20-file run executed).
- **Full 13-stock run (`target/ql-1a/`):** decoded 20 RAWs in `14.94s`; total elapsed `169.36s`.
- **Same picture criterion:** `mean diff <= 1.0 / 255` per channel AND `|EV| <= 0.01`.

| Stock | Time (s) | dR (/255) | dG (/255) | dB (/255) | EV (ql - td) | Chroma (ql/td) | Same picture | Sheet |
|---|---:|---:|---:|---:|---:|---:|:---:|---|
| `fujifilm_c200` | 12.88 | 9.369 | 5.154 | 6.248 | -0.0966 | 1.0113 | no | `target/ql-1a/sheets/fujifilm_c200.jpg` |
| `fujifilm_pro_400h` | 11.77 | 6.022 | 3.887 | 5.712 | -0.0681 | 0.9481 | no | `target/ql-1a/sheets/fujifilm_pro_400h.jpg` |
| `fujifilm_provia_100f` | 10.99 | 8.012 | 8.641 | 6.157 | -0.1979 | 1.0288 | no | `target/ql-1a/sheets/fujifilm_provia_100f.jpg` |
| `fujifilm_velvia_100` | 11.94 | 6.544 | 5.614 | 6.811 | -0.0880 | 0.9541 | no | `target/ql-1a/sheets/fujifilm_velvia_100.jpg` |
| `fujifilm_xtra_400` | 13.71 | 9.627 | 4.787 | 6.795 | -0.0711 | 1.0059 | no | `target/ql-1a/sheets/fujifilm_xtra_400.jpg` |
| `kodak_ektachrome_100` | 11.14 | 5.292 | 5.776 | 4.515 | -0.0818 | 1.0071 | no | `target/ql-1a/sheets/kodak_ektachrome_100.jpg` |
| `kodak_ektar_100` | 12.30 | 9.694 | 4.483 | 6.060 | -0.0852 | 0.9994 | no | `target/ql-1a/sheets/kodak_ektar_100.jpg` |
| `kodak_gold_200` | 11.68 | 7.387 | 4.738 | 6.606 | -0.0789 | 0.9398 | no | `target/ql-1a/sheets/kodak_gold_200.jpg` |
| `kodak_kodachrome_64` | 11.36 | 7.057 | 6.231 | 5.271 | -0.1041 | 1.0738 | no | `target/ql-1a/sheets/kodak_kodachrome_64.jpg` |
| `kodak_portra_160` | 11.48 | 7.071 | 4.701 | 5.953 | -0.0843 | 0.9595 | no | `target/ql-1a/sheets/kodak_portra_160.jpg` |
| `kodak_portra_400` | 11.76 | 8.678 | 4.898 | 5.625 | -0.1041 | 1.0255 | no | `target/ql-1a/sheets/kodak_portra_400.jpg` |
| `kodak_portra_800` | 11.56 | 7.509 | 4.105 | 5.398 | -0.0822 | 0.9916 | no | `target/ql-1a/sheets/kodak_portra_800.jpg` |
| `kodak_ultramax_400` | 11.57 | 7.533 | 4.227 | 5.490 | -0.0771 | 0.9841 | no | `target/ql-1a/sheets/kodak_ultramax_400.jpg` |

- **Kodak Vision3 250D (Qlick Lab `0.3.4` profile) via `render_film_ql`:** `target/ql-1a/vision3_250d_ql_034/P1100528_qlick_034.jpg` (`0.28s`).
- Visual inspection of `target/ql-1a/sheets/kodak_portra_400.jpg` and `target/ql-1a/sheets/fujifilm_provia_100f.jpg` confirmed upright 4-up layout (`TODAY` above `QLICK`).

### Could not verify

- Linux build with `openblas-src` (run on macOS only).

---

## Review

*Written by the architect.*

### Review 1 · **Changes requested** (2026-12-01)

**Checked:** the diff (`main...ql-1a`, 8 files): the renamed git dependencies pinned to `fa638a6` behind `film-ql`; the
root `[patch.crates-io]` for Qlick Lab's rawler 0.8, which leaves Rollchrome's own rawler 0.7.2 alone; the copied
`hanatos2025_…` lookup table written only into the unpacked data directory; credits added. Re-run: `cargo tree` without
`film-ql` shows no Qlick Lab crate; `qlick_lab_s_engine_reads_a_0_3_4_profile` passes. The measurement is clear:
**with Qlick Lab's defaults, its engine does not give today's picture** on any of the 13 stocks (5–10 / 255, −0.07 to
−0.20 EV).

**Two changes:**

1. **A second Qlick variant, "matched".** Your report lists Qlick Lab's defaults that Rollchrome's engine does not have:
   `apply_hanatos2025_adaptation_window`, `use_cat16` with `output_adaptation = ViaD65`, `spectral_boundary = Guard`,
   input and output gamut compression, `scanner.unsharp_mask`. Add `render_film_ql_matched`, which is `render_film_ql`
   with each of those set to whatever reproduces upstream spektrafilm-rs `9dd59b0`'s behaviour (off, or the old mode;
   read upstream's code to know which). Run `film_engines` again with three rows per sheet (today, Qlick defaults, Qlick
   matched) and a second table for today ↔ Qlick matched. Report which settings had no "upstream" setting, if any.
   This decides one engine or two: if "matched" is the same picture (the brief's criterion), Rollchrome can run on
   Qlick Lab's engine alone.
2. **The gate.** `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings` fails on
   `APPLE_FALLBACK_WARNING` (`tools/develop.rs:38`), unused without `apple-raw`: put it under the same `cfg` as its one
   use. It was latent on `main`; this brief's gate exposed it. Show the gate clean.

Battery rule as before (the laptop is at 37%).

---

### Report 2 (Review 1 response)

#### 1. `render_film_ql_matched` and upstream `9dd59b0` parity

Checked upstream `spektrafilm-rs` `9dd59b0` (`crates/spektrafilm-core/src/params.rs`) against Qlick Lab `fa638a6`:

- **Changed in Qlick Lab and restored to upstream `9dd59b0` in `render_film_ql_matched`:**
  - `io.input_gamut_compress`: `algorithm = "xy"`, `knee = [0.0, 1.0, 6.0]`, `boundary = "locus"`, `center = "reference"` (Qlick Lab defaults: `knee = [0.815, 1.0, 1.2]`, `boundary = "inscribed_hull"`, `center = "D65"`).
  - `io.output_gamut_compress`: `algorithm = "cam16ucs"`, `knee = [0.0, 1.0, 6.0]`, `lightness_compression = Some([0.7, 1.0, 2.2])` (Qlick Lab defaults: `algorithm = "oklch"`, `knee = [0.95, 1.0, 1.6]`, `lightness_compression = Some([0.95, 1.0, 1.6])`).
  - `settings.output_adaptation = OutputAdaptation::Direct` (Qlick Lab default: `ViaD65`).
  - `settings.spectral_boundary = SpectralBoundary::Upstream` (Qlick Lab default: `Guard`).
- **Already identical between upstream `9dd59b0` and Qlick Lab `fa638a6` defaults:**
  - `settings.apply_hanatos2025_adaptation_window = true`
  - `settings.use_cat16 = true`
  - `scanner.unsharp_mask = [0.7, 0.7]`
- **Settings with no "upstream" setting:** none of the listed settings lacked an upstream counterpart in Qlick Lab's API.

#### 2. `APPLE_FALLBACK_WARNING` gate fix

- [`crates/rollchrome-core/src/tools/develop.rs`](../../crates/rollchrome-core/src/tools/develop.rs): Added `#[cfg(all(feature = "apple-raw", target_os = "macos"))]` to `APPLE_FALLBACK_WARNING`, matching all three call sites.

#### 3. Gates (all clean after final edit)

- `cargo fmt --all --check`: `0` (clean)
- `cargo clippy --workspace --all-targets -- -D warnings`: `0` (clean)
- `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings`: `0` (clean)
- `cargo build --workspace`: `0` (clean)
- `cargo test --workspace`: `1247 passed, 0 failed, 5 ignored` (unchanged)
- `cargo test -p rollchrome-core --features film`: `574 passed, 0 failed, 3 ignored` (unchanged)
- `cargo test -p rollchrome-core --features film,film-ql`: `575 passed, 0 failed, 3 ignored`

#### 4. `film_engines` rerun (3 variants × 13 stocks × 20 RW2s at 1920 px, `target/ql-1a/`)

Decoded 20 RAWs in `14.65s`; total elapsed `256.69s`. Sheets updated to 3 rows (`TODAY`, `QLICK`, `QLICK MATCHED`) under `target/ql-1a/sheets/<stock>.jpg`.

**Table 1: today ↔ Qlick defaults**

| Stock | Time (s) | dR (/255) | dG (/255) | dB (/255) | EV (ql - td) | Chroma (ql/td) | Same picture |
|---|---:|---:|---:|---:|---:|---:|:---:|
| `fujifilm_c200` | 19.91 | 9.369 | 5.154 | 6.248 | -0.0966 | 1.0113 | no |
| `fujifilm_pro_400h` | 18.20 | 6.022 | 3.887 | 5.712 | -0.0681 | 0.9481 | no |
| `fujifilm_provia_100f` | 17.14 | 8.012 | 8.641 | 6.157 | -0.1979 | 1.0288 | no |
| `fujifilm_velvia_100` | 18.96 | 6.544 | 5.614 | 6.811 | -0.0880 | 0.9541 | no |
| `fujifilm_xtra_400` | 21.61 | 9.627 | 4.787 | 6.795 | -0.0711 | 1.0059 | no |
| `kodak_ektachrome_100` | 17.54 | 5.292 | 5.776 | 4.515 | -0.0818 | 1.0071 | no |
| `kodak_ektar_100` | 19.41 | 9.694 | 4.483 | 6.060 | -0.0852 | 0.9994 | no |
| `kodak_gold_200` | 18.26 | 7.387 | 4.738 | 6.606 | -0.0789 | 0.9398 | no |
| `kodak_kodachrome_64` | 17.78 | 7.057 | 6.231 | 5.271 | -0.1041 | 1.0738 | no |
| `kodak_portra_160` | 18.22 | 7.071 | 4.701 | 5.953 | -0.0843 | 0.9595 | no |
| `kodak_portra_400` | 18.61 | 8.678 | 4.898 | 5.625 | -0.1041 | 1.0255 | no |
| `kodak_portra_800` | 18.15 | 7.509 | 4.105 | 5.398 | -0.0822 | 0.9916 | no |
| `kodak_ultramax_400` | 17.89 | 7.533 | 4.227 | 5.490 | -0.0771 | 0.9841 | no |

**Table 2: today ↔ Qlick matched**

| Stock | Time (s) | dR (/255) | dG (/255) | dB (/255) | EV (qm - td) | Chroma (qm/td) | Same picture |
|---|---:|---:|---:|---:|---:|---:|:---:|
| `fujifilm_c200` | 19.91 | 7.226 | 5.161 | 6.062 | -0.1011 | 0.9626 | no |
| `fujifilm_pro_400h` | 18.20 | 4.692 | 3.859 | 5.746 | -0.0713 | 0.9131 | no |
| `fujifilm_provia_100f` | 17.14 | 7.922 | 8.439 | 5.535 | -0.2038 | 1.0072 | no |
| `fujifilm_velvia_100` | 18.96 | 6.731 | 5.289 | 4.903 | -0.0966 | 0.9154 | no |
| `fujifilm_xtra_400` | 21.61 | 7.108 | 4.659 | 6.019 | -0.0765 | 0.9518 | no |
| `kodak_ektachrome_100` | 17.54 | 4.899 | 5.622 | 3.760 | -0.0865 | 0.9805 | no |
| `kodak_ektar_100` | 19.41 | 7.370 | 4.414 | 6.119 | -0.0880 | 0.9573 | no |
| `kodak_gold_200` | 18.26 | 6.370 | 4.751 | 6.753 | -0.0813 | 0.9101 | no |
| `kodak_kodachrome_64` | 17.78 | 6.502 | 6.098 | 4.372 | -0.1083 | 1.0447 | no |
| `kodak_portra_160` | 18.22 | 5.726 | 4.717 | 6.229 | -0.0868 | 0.9278 | no |
| `kodak_portra_400` | 18.61 | 7.145 | 4.865 | 5.776 | -0.1067 | 0.9891 | no |
| `kodak_portra_800` | 18.15 | 6.237 | 4.110 | 5.595 | -0.0844 | 0.9589 | no |
| `kodak_ultramax_400` | 17.89 | 6.342 | 4.233 | 5.671 | -0.0793 | 0.9516 | no |

- **Kodak Vision3 250D (Qlick Lab `0.3.4` profile):** `target/ql-1a/vision3_250d_ql_034/P1100528_qlick_034.jpg` (`0.29s`).

### Review 2 · **Approved** (2026-12-01)

`cde45ac`: `render_film_ql_matched` sets Qlick Lab's four changed defaults back to upstream `9dd59b0`'s (gamut
compression in and out, output adaptation, spectral boundary); the other three listed were already the same.
`APPLE_FALLBACK_WARNING` is under its use's `cfg`. Re-run: fmt clean; `cargo clippy --workspace` and
`cargo clippy -p rollchrome-core --features film,film-ql` clean; `qlick_lab_s_engine_reads_a_0_3_4_profile` passed in
Review 1. **The full test suite was not re-run by the reviewer** (the laptop was at 26% on battery); the counts are the
report's (workspace 1247, film 574, film+film-ql 575), and since Review 1 the only change outside the optional feature is
one `cfg` attribute.

**Answer: two engines.** Matched or not, Qlick Lab's engine gives a different picture on all 13 kept stocks
(3.8–8.4 / 255, −0.07 to −0.20 EV): the difference is in the engine's code, not its settings. QL-1b keeps the 13 on
Rollchrome's engine and runs Vision3, the cinematic stocks and the new stocks on Qlick Lab's, with its defaults (the
look the owner chose in QL-0).
