# `QL-1a` · Qlick Lab's film engine: one engine or two?

> **Status:** briefed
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

*Written by the implementer.*

---

## Review

*Written by the architect.*
