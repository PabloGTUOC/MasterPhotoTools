# `QL-2` · Live corrections in Develop: temperature, tint, contrast, highlights, shadows

> **Status:** briefed
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-2` · **Branch:** `ql-2`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules** (G1–G11) and **Gates**. `AGENTS.md`.
- `docs/rollchrome/qlick-lab-plan.md`, and `docs/briefs/QL-1b.md` (Review 2), for the two film engines.
- `crates/rollchrome-core/src/tools/develop.rs`: `DevelopItem`, `DevelopAction` (how `apple_noise_reduction`
  and `capture_sharpening` were added without changing an old plan's serialisation), `develop_one`.
- `crates/rollchrome-core/src/media/develop/preview.rs` (`DevelopPreview`), `media/develop/apple.rs`
  (`AppleOptions`, `apply_apple_options`, `apple_defaults`).
- `crates/rollchrome-desktop/src/commands/develop.rs` (`develop_neutral_defaults`).
- `frontend/rollchrome/src/developState.ts` (`PhotoAssignment`) and `frontend/rollchrome/src/views/Develop.vue`: the
  exposure slider (`onExposureInput`, `onExposureChange`) is the pattern every new control follows.
- Qlick Lab at `fa638a6` (in `~/.cargo/git/checkouts/qlick-lab-*/fa638a6/`):
  `crates/spektrafilm-core/src/prep.rs` (`PrepParams`, `apply_linear`) and
  `macos/Sources/QlickLab/Develop/DevelopControls.swift` (`whitepoint`, `adaptation`, `matrix`).

### Goal

The owner liked Qlick Lab's *"functions to correct on the spot temp, exposure, etc."*. Develop has exposure today.
QL-2 adds **temperature, tint, contrast, highlights and shadows**, per photograph like exposure, live in the preview,
and the same in the developed file.

They work on **every look**:

- Rollchrome's neutral, the camera looks and LUTs, and both film engines: on the **scene-linear ProPhoto data before
  the look**. On a film look that is the light reaching the negative, as Qlick Lab does it.
- Apple's neutral: through **`CIRAWFilter`'s own controls** where it has them, so the result stays Apple's rendering.

One definition of each control, taken from Qlick Lab, so a slider means the same thing whichever look is chosen.

### Change

**1. The scene-linear corrections: `crates/rollchrome-core/src/media/develop/corrections.rs` (new).**

- `pub struct Corrections { pub temperature: Option<f32>, pub tint: f32, pub contrast: f32, pub highlights: f32,
  pub shadows: f32 }`, `Default` all neutral (`None`, zeros), `fn is_identity(&self) -> bool`.
- `fn validate(&self) -> Result<(), Error>`. The ranges are `Error::Refused` outside them, and non-finite values are
  refused too:
  - `temperature` 2000–12000 K;
  - `tint`, `contrast`, `highlights` and `shadows` −100–100.
- `pub fn as_shot_white(raw: &[u8]) -> Option<(f32, f32)>`: the camera's as-shot white as (kelvin, Qlick-style tint
  multiplier). Read it from the as-shot white balance and the camera matrix that `develop_linear` already uses
  (rawler: pure Rust, so G2 holds). Its xy goes through Qlick's `neutralising` search (bisection on temperature over
  `whitepoint`, then tint) ported from the Swift.
- `pub fn apply(pixels: &mut [[f32; 3]], c: &Corrections, as_shot_kelvin: f32)`, on linear ProPhoto (D50):
  - **White balance first.** In XYZ: `adaptation(whitepoint(T), whitepoint(as_shot_kelvin))`, CAT02 as in Qlick's
    `adaptation`. Then the tint as Qlick's `tintXYZ` with the multiplier `m = 2^(−tint / 200)`. Positive tint is
    magenta, negative is green, ±100 is half a stop on green. `temperature: None` or equal to as-shot, and tint 0,
    is the identity. A higher temperature makes the photograph warmer, as in Lightroom and Qlick Lab.
  - **Then highlights, shadows, contrast**, ported from Qlick Lab's `prep::apply_linear` for those three only, the
    same formulas and order, on our ProPhoto data. Qlick's highlights range is −180–100; ours is −100–100.
  - **Port, do not depend:** this must work without `film-ql`, and on Linux. Credit Qlick Lab (GPL-3.0-only, through
    Negs) in the file's header, and in a new **Code** section at the end of `film-data/CREDITS.md`.
  - **The identity changes no bit.** Return early, as Qlick's does.
- `media/develop/mod.rs` re-exports it.

**2. The develop path, `tools/develop.rs`.**

- `DevelopItem` and `DevelopAction` gain `temperature: Option<f32>`, `tint`, `contrast`, `highlights` and `shadows`
  (`f32`).
- All are `#[serde(default)]`, and on `DevelopAction` they are skipped when neutral (`skip_serializing_if`), so an
  old plan serialises byte for byte as before and an automation's `plan_sha256` stays valid. Test that.
- Planning validates them (`Corrections::validate`).
- `develop_one`, Rollchrome's path: apply after capture sharpening and before the look, for `Neutral`, `Look` and
  `Film` alike. `as_shot_white` is read once per photograph.
- **Apple's neutral** (`apple-raw`): extend `AppleOptions` with the five, and map them in `apply_apple_options`:
  - **Temperature and tint:** `setNeutralTemperature(T)`. `setNeutralTint(apple_default_tint + tint)`, where Apple's
    tint is read from the fresh filter, as `apple_defaults` does.
  - **Contrast:** `setContrastAmount` if `isContrastSupported`, mapped from −100–100 onto Apple's range around its
    default. Measure the range and say it in the report.
  - **Highlights and shadows:** `CIRAWFilter` has no highlights amount. Use Core Image's `CIHighlightShadowAdjust`
    on the filter's output in the same Core Image graph. `inputHighlightAmount`, 1 = none, takes `1 − highlights/100`
    for negative values only: positive highlights brighten, and that filter cannot. For positive highlights, say in
    the report what you did. `inputShadowAmount` takes `shadows / 100`.
  - If `boostShadowAmount` or another `CIRAWFilter` control does either job better, measured, use it and say why.
  - `apple_defaults` also returns Apple's as-shot temperature and tint.
- **The fallback.** When Apple's engine fails and Rollchrome's neutral is used instead (`APPLE_FALLBACK_WARNING`),
  the corrections apply through the Rollchrome path.

**3. The preview, `media/develop/preview.rs`.** `DevelopPreview` applies the corrections to its cached linear data
before the look, every render. It keeps the uncorrected cache so moving a slider never re-decodes. Apple's preview
passes them to `render_apple_preview` the same way. `as_shot_white` is computed once when the preview is built.

**4. Desktop and CLI.**

- `develop_neutral_defaults` returns as-shot temperature and tint for both engines: Apple's from `CIRAWFilter`,
  Rollchrome's from `as_shot_white`.
- Wherever `DevelopItem` reaches Rust from the CLI, MCP or automation, the new fields are accepted, with defaults.

**5. The screen, `Develop.vue` and `developState.ts`.**

- `PhotoAssignment` gains the five, all optional. Absent means neutral; `temperature` absent means as shot.
- A **"Light"** group in Develop's settings panel, under exposure, in this order:
  - Temperature: slider and number, in K, from 2000 to 12000, starting at the photograph's as-shot value from
    `develop_neutral_defaults`. The as-shot value is marked on the track.
  - Tint, Contrast, Highlights, Shadows: −100 to 100, starting at 0.
- Each behaves as the exposure slider does:
  - it applies to the selection;
  - a mixed selection shows "mixed";
  - double-click resets, temperature to as shot;
  - the preview follows on input, at draft size while dragging and full size on release.
- The design language holds: tokens only, no radius over 2 px, controls at 16 px.

**6. Docs.**

- `docs/rollchrome/manual-verification.md`: a new `MV-40` with checks for each control on Apple's neutral,
  Rollchrome's neutral, a Rollchrome-engine film (Portra 400) and a Qlick-engine film (Vision3 250D).
- `qlick-lab-plan.md`'s QL-2 row gets its status.

### Do not touch

- Edit and Batch: frozen.
- The looks, the film engines, `render_stock` and `render_film`: the corrections act on their input, not inside
  them.
- `PrepParams` inside Qlick's pipeline stays at its default: both engines must see the same corrected input.
- The neutral calibration (`apply_neutral`) and the LX100 tuning.

### Acceptance

- [ ] **Identity:** with all corrections neutral, every look's output is byte-identical to `main`'s, on P1100528
  (owner's `~/Desktop/Revelar/IN`, read-only) at 1920 px. Check four looks: `neutral`, `neutral-rollchrome`,
  `film:kodak_portra_400` and `film:kodak_vision3_250d`. Use a test or an example; report it.
- [ ] **As shot:** `as_shot_white` on the four test RAW fixtures used by `develop_tests.rs`, against Apple's
  `CIRAWFilter.neutralTemperature`, within 150 K each. Report every pair.
- [ ] **Each control moves what it says, on every path.** P1100528 at 1920 px, on `neutral-rollchrome`,
  `film:kodak_portra_400`, `film:kodak_vision3_250d` and (macOS) `neutral`, each control at both ends:
  - temperature ±2000 K from as shot changes mean (R − B) with the sign of the change (warmer = R − B up);
  - tint +100 lowers mean G relative to (R + B)/2, and −100 raises it;
  - contrast +100 raises the standard deviation of luminance, and −100 lowers it;
  - highlights −100 lowers the 99th luminance percentile and moves the median by less than 3%;
  - shadows +100 raises the 5th percentile and moves the 95th by less than 3%.

  Report the table of numbers, 4 looks × 5 controls × 2 ends.
- [ ] **The port is faithful:** under `film-ql`, `corrections::apply` for highlights, shadows and contrast matches
  `ql_spektrafilm_core::prep::apply_linear` with the same values, within 1e-5. Compare on a 64×64 gradient after
  the ProPhoto↔its-space conversion Qlick does, or compare in Qlick's input space if you call it with
  `"ProPhoto RGB"`. Say which.
- [ ] **Old plans unchanged:** a plan JSON from `main` with no corrections serialises to the same bytes.
- [ ] **Live:** `check:develop` gains assertions:
  - the five controls exist in the order above;
  - moving each one sends a preview request carrying it, from the harness's recorded calls;
  - double-click resets temperature to the stub's as-shot value;
  - a mixed selection shows "mixed".

  Count 36 → more.
- [ ] **Preview time:** the time `corrections::apply` adds at `PREVIEW_MAX_EDGE` and at draft size, on the M4 Pro,
  median of 20. Budget: ≤ 15 ms at full preview size. Report it.
- [ ] New Rust tests, at least:
  - `neutral_corrections_change_no_bit`
  - `a_higher_temperature_is_warmer`
  - `tint_plus_is_magenta`
  - `highlights_minus_pulls_down_the_brightest_and_leaves_the_middle`
  - `shadows_plus_lifts_the_darkest_and_leaves_the_brightest`
  - `contrast_plus_spreads_luminance`
  - `out_of_range_corrections_are_refused`
  - `an_old_plan_serialises_unchanged`
  - `as_shot_white_is_near_apple_s` (apple-raw)
  - `apple_neutral_follows_temperature` (apple-raw)
- [ ] Counts before → after for every gate; every test accounted for.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace                                 # 1256 → ? (5 ignored)
cargo test -p phototools-core                          # 546 (unchanged)
cargo test -p rollchrome-core                          # 550 → ?
cargo test -p rollchrome-core --features apple-raw     # 559 → ?
cargo test -p rollchrome-core --features film          # 573 → ? (3 ignored)
cargo test -p rollchrome-core --features film,film-ql  # 583 → ? (3 ignored)
cargo test -p rollchrome-desktop                       # 31 → ?
cargo test -p rollchrome-cli                           # 8 → ?
npm --prefix frontend/shared run build
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
npm --prefix frontend/rollchrome run check:develop     # 36 → more
npm --prefix frontend/rollchrome run check:shell
```

**Battery and compute:** before any run longer than a minute, run `pmset -g batt | head -1`. On battery and below 30%,
stop and ask. The full suite with `film-ql` takes well over half an hour. Images at 1920 px only, one photograph for
the measurements.

### Report back

In **Report** below:

- what you did, file by file;
- the formulas as ported, with Qlick Lab's file and line for each;
- Apple's control ranges as measured;
- the three tables (as shot, controls, preview time);
- anything that deviates, and why;
- every gate's actual output;
- anything you could not verify.

Do not tick the acceptance boxes above; the review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect.*
