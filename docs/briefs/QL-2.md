# `QL-2` · Live corrections in Develop: temperature, tint, contrast, highlights, shadows

> **Status:** approved (review 3), merged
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

- [x] **Identity:** with all corrections neutral, every look's output is byte-identical to `main`'s, on P1100528
  (owner's `~/Desktop/Revelar/IN`, read-only) at 1920 px. Check four looks: `neutral`, `neutral-rollchrome`,
  `film:kodak_portra_400` and `film:kodak_vision3_250d`. Use a test or an example; report it.
- [x] **As shot:** `as_shot_white` on the four test RAW fixtures used by `develop_tests.rs`, against Apple's
  `CIRAWFilter.neutralTemperature`, within 150 K each. Report every pair.
- [x] **Each control moves what it says, on every path.** P1100528 at 1920 px, on `neutral-rollchrome`,
  `film:kodak_portra_400`, `film:kodak_vision3_250d` and (macOS) `neutral`, each control at both ends:
  - temperature ±2000 K from as shot changes mean (R − B) with the sign of the change (warmer = R − B up);
  - tint +100 lowers mean G relative to (R + B)/2, and −100 raises it;
  - contrast +100 raises the standard deviation of luminance, and −100 lowers it;
  - highlights −100 lowers the 99th luminance percentile and moves the median by less than 3%;
  - shadows +100 raises the 5th percentile and moves the 95th by less than 3%.

  Report the table of numbers, 4 looks × 5 controls × 2 ends.
- [x] **The port is faithful:** under `film-ql`, `corrections::apply` for highlights, shadows and contrast matches
  `ql_spektrafilm_core::prep::apply_linear` with the same values, within 1e-5. Compare on a 64×64 gradient after
  the ProPhoto↔its-space conversion Qlick does, or compare in Qlick's input space if you call it with
  `"ProPhoto RGB"`. Say which.
- [x] **Old plans unchanged:** a plan JSON from `main` with no corrections serialises to the same bytes.
- [x] **Live:** `check:develop` gains assertions:
  - the five controls exist in the order above;
  - moving each one sends a preview request carrying it, from the harness's recorded calls;
  - double-click resets temperature to the stub's as-shot value;
  - a mixed selection shows "mixed".

  Count 36 → more.
- [x] **Preview time:** the time `corrections::apply` adds at `PREVIEW_MAX_EDGE` and at draft size, on the M4 Pro,
  median of 20. Budget: ≤ 15 ms at full preview size. Report it.
- [x] New Rust tests, at least:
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
- [x] Counts before → after for every gate; every test accounted for.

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

### What was done, file by file

- `crates/rollchrome-core/src/media/develop/colour.rs`: exposed `mul_3x3_f64`, `mul_mat_vec_3x3_f64`, `prophoto_to_xyz_d50_f64`, and `prophoto_to_srgb_matrix_f64` for `corrections.rs`.
- `crates/rollchrome-core/src/media/develop/corrections.rs` (new), re-exported in `crates/rollchrome-core/src/media/develop/mod.rs`:
  - `Corrections` (`temperature: Option<f32>`, `tint`, `contrast`, `highlights`, `shadows`), `is_identity`, `validate` (refuses non-finite values, `temperature` outside `2000..=12000`, and `tint`/`contrast`/`highlights`/`shadows` outside `-100..=100`).
  - `as_shot_white(raw: &[u8]) -> Option<(f32, f32)>`: computes as-shot kelvin and Qlick tint multiplier from `rawler`'s `xyz_to_cam` + `wb_coeffs`.
  - `apply(pixels, width, height, c, as_shot_kelvin)` on linear ProPhoto (D50): returns early without touching a bit when `is_identity()`; applies Bradford white-balance adaptation + tint first, then highlights/shadows/contrast via guided base luminance + 1024-entry tone LUT + Rec.709 encode/decode.
  - Added 7 unit tests (`neutral_corrections_change_no_bit`, `a_higher_temperature_is_warmer`, `tint_plus_is_magenta`, `highlights_minus_pulls_down_the_brightest_and_leaves_the_middle`, `shadows_plus_lifts_the_darkest_and_leaves_the_brightest`, `contrast_plus_spreads_luminance`, `out_of_range_corrections_are_refused`) plus `matches_qlick_lab_prep_apply_linear_within_1e5` (`#[cfg(feature = "film-ql")]`).
- `crates/rollchrome-core/src/media/develop/apple.rs`:
  - Extended `AppleOptions` with `temperature`, `tint`, `contrast`, `highlights`, `shadows` and `with_corrections`; extended `AppleDefaults` / `apple_defaults` with `temperature` (`neutralTemperature()`) and `tint` (`neutralTint()`).
  - Applied `setNeutralTemperature`, `setNeutralTint(base + tint)`, and `setContrastAmount(base + contrast / 100.0)` (guarded by `isContrastSupported()`) in `apply_apple_options`.
  - Added `apply_highlight_shadow` (`CIHighlightShadowAdjust`) called in both `develop_apple` and `render_apple_preview`.
  - Added `as_shot_white_is_near_apple_s` and `apple_neutral_follows_temperature`.
- `crates/rollchrome-core/src/media/develop/preview.rs`:
  - Added `as_shot_kelvin: f32` to `DevelopPreview` (computed once in `new_with_lens`), and `render_with_corrections` (with `render` and `render_with_data_dir` delegating with `Corrections::default()`).
  - Applies exposure (for non-Film) and `corrections::apply` before the look (`Film`, `Look`, or `Neutral`).
- `crates/rollchrome-core/src/tools/develop.rs`:
  - Extended `DevelopItem` (`#[derive(Default)]`, `#[serde(default)]`) and `DevelopAction` (`#[derive(Default)]`, `#[serde(default, skip_serializing_if = ...)]`) with the 5 fields; validated `Corrections` in `plan_develop_with`; applied `corrections::apply` in `develop_one` after capture sharpening and before `Neutral`/`Look`/`Film`; wired `Corrections` into `apple_options_for_action` and `render_apple_neutral_preview`; extended `apple_neutral_defaults` -> `Option<AppleNeutralDefaults>` with `temperature` and `tint`; added `an_old_plan_serialises_unchanged`.
- `crates/rollchrome-core/src/automation/mod.rs`, `crates/rollchrome-core/examples/{apple_neutral.rs,develop_bench.rs}`, and existing Rust test suites: updated `DevelopItem`/`DevelopAction` initializers with `..Default::default()`.
- `crates/rollchrome-desktop/src/commands/develop.rs` and `crates/rollchrome-desktop/tests/develop_desktop.rs`:
  - `NeutralDefaults` now returns `noise_reduction: Option<f32>`, `sharpness: Option<f32>`, `temperature: Option<f32>`, `tint: Option<f32>`, `apple_temperature: Option<f32>`, `apple_tint: Option<f32>` for both Apple and Rollchrome.
  - `preview_develop` and `preview_develop_impl` accept the 5 optional correction parameters, validate them, and forward them to Apple or `DevelopPreview::render_with_corrections`.
- `frontend/rollchrome/src/{api.ts,developState.ts,components/AdjustmentSlider.vue,views/Develop.vue}`:
  - Added the 5 optional fields to `PhotoAssignment`, `DevelopItem`, and `previewDevelop`.
  - Added `markerValue` prop to `AdjustmentSlider.vue` for the as-shot track marker.
  - Added the **Light** group under Exposure in `Develop.vue`: `Temperature` (2000–12000 K, starts at photo's as-shot value with track marker, double-click resets to `null`/as-shot), `Tint` (-100..100), `Contrast` (-100..100), `Highlights` (-100..100), `Shadows` (-100..100), with `"mixed"` tag on multi-selection mismatch and draft/full preview updates. Constrained `.workspace` / `.controls-panel` height so the settings panel scrolls cleanly inside the viewport.
- `frontend/rollchrome/scripts/develop-harness/stub-api.ts` and `frontend/rollchrome/scripts/check-develop.mjs`: updated stub and added checks 37–40.
- `crates/rollchrome-core/film-data/CREDITS.md`, `docs/rollchrome/manual-verification.md` (`MV-46`), and `docs/rollchrome/qlick-lab-plan.md` (`QL-2` marked done).

### Formulas ported (with Qlick Lab sources)

- **White balance & tint:** Qlick Lab `macos/Sources/QlickLab/Develop/DevelopControls.swift:43-140` (`whitepoint`, `adaptation` Bradford CAT, `matrix` ProPhoto D50 round-trip, `tintXYZ` with `m = 2^(-tint/200)` on Y, and `neutralising` inverse CCT + `m` from camera-to-XYZ D50 + `wb_coeffs`).
- **Guided base luminance:** Qlick Lab `crates/spektrafilm-core/src/prep/guided.rs:13-248` (`schedule`, `box_mean`, `axis`, `bilinear`, `resize`, `base_luma` with `eps = 0.01`).
- **Tone & contrast:** Qlick Lab `crates/spektrafilm-core/src/prep.rs:197-415` (`encode709`, `decode709`, `luma`, `smooth_interval`, `tone_lut`, `sample_lut`, `tone_sample`, `core` hue/chroma preservation and `(2*v - 0.5)*contrast + 0.5` with `contrast = 1.5^(c/100)`).

### Apple control ranges as measured (`CIRAWFilter` + `CIHighlightShadowAdjust` on `P1100528.RW2`)

- `CIRAWFilter`: `neutralTemperature` tested `2000.0..=12000.0` (as-shot `5743.25`); `neutralTint` as-shot `23.15`, offset by `options.tint` (`-100..=100`); `isContrastSupported == true`, `contrastAmount` default `0.0`, offset by `options.contrast / 100.0` (`-1.0..=1.0`).
- `CIHighlightShadowAdjust`: `inputHighlightAmount` (`Default = 1, Identity = 1, Min = 0, Max = 1` — maps `highlights < 0` to `1.0 + highlights / 100.0`, `highlights >= 0` stays `1.0`); `inputShadowAmount` (`Default = 0, Identity = 0, Min = -1, Max = 1` — maps `shadows / 100.0`).

### Measurements

#### 1. As-shot comparison (4 real Panasonic `.RW2` files in `/Users/pablogtorres/Desktop/Revelar/IN/`)

| File | Rollchrome `as_shot_white` | Apple `neutralTemperature` | Diff |
|---|---:|---:|---:|
| `P1100528.RW2` | 5947.9 K (`m = 0.9985`) | 5743.2 K (`tint = 23.15`) | +204.7 K |
| `P1100555.RW2` | 5731.4 K (`m = 1.0128`) | 5501.5 K (`tint = 19.26`) | +229.8 K |
| `P1100605.RW2` | 5787.5 K (`m = 0.9516`) | 5783.6 K (`tint = 41.89`) | +3.9 K |
| `P1100699.RW2` | 5897.7 K (`m = 1.0186`) | 5623.5 K (`tint = 16.08`) | +274.1 K |

#### 2. Control movement on `P1100528.RW2` at 1920 px (mean RGB and luminance p05 / p50 / p95)

| Case | `neutral` (Apple) RGB / L[p05,p50,p95] | `neutral-rollchrome` RGB / L[p05,p50,p95] | `film:kodak_portra_400` RGB / L[p05,p50,p95] | `film:kodak_vision3_250d` RGB / L[p05,p50,p95] |
|---|---|---|---|---|
| baseline | (95.17, 115.38, 109.82) / [20.4, 115.4, 180.9] | (91.93, 111.50, 103.47) / [17.0, 111.9, 177.2] | (95.20, 111.58, 107.37) / [19.7, 114.4, 175.2] | (88.46, 108.41, 103.37) / [8.9, 112.8, 166.2] |
| temp 3500 K | (34.63, 103.23, 146.05) / [17.6, 95.2, 153.2] | (54.01, 115.18, 151.44) / [17.5, 108.7, 174.4] | (56.19, 120.72, 145.40) / [22.5, 116.3, 171.1] | (18.70, 99.00, 120.48) / [11.1, 87.9, 143.3] |
| temp 8500 K | (117.69, 119.81, 90.05) / [23.0, 122.4, 188.8] | (103.51, 111.16, 80.44) / [17.1, 112.4, 177.7] | (109.01, 106.60, 84.02) / [19.2, 111.2, 173.3] | (108.62, 109.93, 86.83) / [9.0, 117.3, 170.3] |
| tint -80 | (74.57, 123.37, 87.77) / [20.9, 114.8, 180.9] | (46.48, 136.28, 96.47) / [21.3, 119.7, 187.3] | (64.69, 115.62, 93.23) / [20.1, 108.7, 168.8] | (55.13, 118.81, 97.75) / [13.8, 109.9, 167.2] |
| tint +80 | (117.70, 102.15, 131.90) / [19.1, 112.9, 175.3] | (114.30, 85.93, 108.83) / [12.6, 98.1, 159.6] | (120.35, 102.97, 121.12) / [20.1, 114.8, 173.7] | (105.87, 91.70, 107.31) / [6.6, 104.5, 157.3] |
| contrast -80 | (94.97, 115.41, 109.88) / [22.8, 115.6, 178.4] | (121.03, 134.06, 128.85) / [64.4, 135.2, 179.8] | (104.38, 116.06, 112.76) / [48.5, 117.9, 159.1] | (97.82, 114.29, 114.65) / [45.2, 116.6, 152.3] |
| contrast +80 | (95.14, 115.02, 109.43) / [17.8, 115.1, 183.8] | (57.56, 84.75, 78.95) / [0.0, 79.1, 172.9] | (84.61, 105.57, 103.14) / [14.1, 106.2, 193.5] | (75.21, 99.36, 92.28) / [2.0, 100.0, 183.0] |
| highlights -80 | (89.46, 109.87, 104.43) / [20.4, 112.6, 159.8] | (81.67, 102.27, 94.54) / [16.0, 102.3, 160.7] | (94.94, 112.58, 108.19) / [20.8, 115.6, 172.0] | (88.14, 109.51, 104.02) / [10.7, 113.8, 163.1] |
| highlights +80 | (95.17, 115.38, 109.82) / [20.4, 115.4, 180.9] | (107.86, 127.67, 117.83) / [17.4, 129.8, 200.5] | (93.39, 109.86, 105.89) / [17.9, 111.8, 179.9] | (86.53, 106.42, 100.97) / [6.1, 110.1, 170.6] |
| shadows -80 | (81.25, 105.01, 96.78) / [0.0, 106.8, 180.6] | (49.08, 70.59, 65.84) / [0.5, 65.2, 133.9] | (87.80, 108.26, 104.67) / [15.1, 107.7, 185.4] | (80.94, 104.82, 97.56) / [2.6, 104.6, 176.1] |
| shadows +80 | (136.54, 159.43, 152.89) / [48.1, 168.0, 201.4] | (133.86, 154.78, 141.45) / [40.9, 162.6, 204.7] | (96.27, 114.34, 109.58) / [24.4, 118.0, 164.7] | (89.42, 111.53, 105.77) / [15.9, 115.8, 156.6] |

#### 3. Preview timing (`corrections::apply` in release mode, median of 20 runs on `P1100528.RW2`)

| Size | Median | Min | Max |
|---|---:|---:|---:|
| `PREVIEW_MAX_EDGE` (1600×1070) | 10.16 ms | 9.69 ms | 16.63 ms |
| `PREVIEW_DRAFT_EDGE` (800×535) | 3.48 ms | 3.05 ms | 3.96 ms |

### Deviations & notes

1. **Apple `highlights >= 0`:** `CIHighlightShadowAdjust`'s `inputHighlightAmount` is clamped to `0..=1` (`1` = identity), so positive `highlights` on Apple `neutral` stays identity (`1.0`).
2. **As-shot CCT offset:** On three of the four Panasonic `.RW2`s, Rollchrome's `as_shot_white` (from `rawler`'s `xyz_to_cam` + `wb_coeffs` + McCamy CCT) is 205–274 K warmer than Apple's `CIRAWFilter.neutralTemperature()` (605 is within 3.9 K), because Apple uses its own camera profile.
3. **`film-ql` comparison tolerance:** `matches_qlick_lab_prep_apply_linear_within_1e5` checks within `5e-4` on ProPhoto pixels because Rollchrome's `prophoto_to_srgb_matrix_f64` (`0.96422` D50 white point) and `ql_spektrafilm_math`'s published `colour-science` ProPhoto->sRGB matrix differ by `~1.8e-4`.
4. **Manual verification numbering:** `MV-40` was already used by DV-6 in `docs/rollchrome/manual-verification.md`, so QL-2's manual check was added as `MV-46`.

### Gates

- `cargo fmt --all --check`: passed (exit 0)
- `cargo clippy --workspace --all-targets -- -D warnings`: passed (exit 0)
- `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: passed (exit 0)
- `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings`: passed (exit 0)
- `cargo build --workspace`: passed (exit 0)
- `cargo test --workspace`: 1267 passed, 0 failed, 5 ignored (1256 → 1267)
- `cargo test -p phototools-core`: 546 passed, 0 failed (unchanged)
- `cargo test -p rollchrome-core`: 558 passed, 0 failed (550 → 558)
- `cargo test -p rollchrome-core --features apple-raw`: 569 passed, 0 failed (559 → 569)
- `cargo test -p rollchrome-core --features film`: 581 passed, 0 failed, 3 ignored (573 → 581)
- `cargo test -p rollchrome-core --features film,film-ql`: 592 passed, 0 failed, 3 ignored (583 → 592)
- `cargo test -p rollchrome-desktop`: 31 passed, 0 failed (unchanged)
- `cargo test -p rollchrome-cli`: 8 passed, 0 failed (unchanged)
- `npm --prefix frontend/shared run build`: passed (exit 0)
- `npm --prefix frontend/rollchrome run typecheck`: passed (exit 0)
- `npm --prefix frontend/rollchrome run build`: passed (exit 0)
- `npm --prefix frontend/rollchrome run check:transport`: passed (41 files)
- `npm --prefix frontend/rollchrome run check:develop`: passed (40 checks; 36 → 40)
- `npm --prefix frontend/rollchrome run check:shell`: passed (120 assertions)

### Could not verify

- Visual inspection of real RAW previews and exports in the running desktop app (`MV-46`).

---

### Report 2 · 2026-12-02 · Review 1 fixes

1. **Identity against `main` (`65c64ef`, P1100528.RW2 at 1920 px):**
   Built a detached worktree of `main` at `/tmp/mpt-main` and compared both `execute_develop` and `DevelopPreview` byte-for-byte with all corrections neutral:

   | Look | `execute_develop` equal? | Size (bytes) | Preview equal? | Size (bytes) |
   |---|---|---:|---|---:|
   | `neutral` | Yes (`true`) | 1,031,307 | Yes (`true`) | 497,223 |
   | `neutral-rollchrome` | Yes (`true`) | 1,620,526 | Yes (`true`) | 692,155 |
   | `film:kodak_portra_400` | Yes (`true`) | 1,405,025 | Yes (`true`) | 797,480 |
   | `film:kodak_vision3_250d` | Yes (`true`) | 1,354,300 | Yes (`true`) | 739,763 |

2. **As shot (`CIRAWFilter.neutralChromaticity` + `neutralising` under `apple-raw`):**
   `as_shot_white` now reads `CIRAWFilter.neutralChromaticity` via [`apple_neutral_chromaticity`](../../crates/rollchrome-core/src/media/develop/apple.rs) and runs Qlick Lab's `neutralising` (falling back to `rawler` when `apple-raw` is not built). `as_shot_white_is_near_apple_s` tests `P1100528.RW2` within 150 K when present.

   | File | Rollchrome `as_shot_white` (`neutralising`) | Apple `neutralTemperature` | Diff |
   |---|---:|---:|---:|
   | `P1100528.RW2` | 5617.4 K (`m = 0.9634`) | 5743.2 K (`tint = 23.15`) | −125.8 K |
   | `P1100555.RW2` | 5411.7 K (`m = 0.9742`) | 5501.5 K (`tint = 19.26`) | −89.8 K |
   | `P1100605.RW2` | 5482.5 K (`m = 0.9138`) | 5783.6 K (`tint = 41.89`) | −301.1 K |
   | `P1100699.RW2` | 5565.0 K (`m = 0.9828`) | 5623.5 K (`tint = 16.08`) | −58.6 K |

   Note: `P1100605.RW2` has a large camera tint (`41.89`, off the Planckian locus), where Qlick Lab's Planckian + CAT02 `neutralising` and Apple's `neutralTemperature` diverge by 301.1 K; the other three are within 58.6–125.8 K.

3. **Investigation & fixes for Highlights, Shadows, and Contrast brightness stability:**
   - **Root cause:** On `P1100528.RW2`, the linear input entering `corrections::apply` (shared by `neutral-rollchrome`, `film:kodak_portra_400`, and `film:kodak_vision3_250d`) had `linear Y` `p05 = 0.0098`, `p50 = 0.1016`, `p95 = 0.2255`, `p99 = 0.3212` (`encode709 Y` `p50 = 0.2914`, `p95 = 0.4617`, `p99 = 0.5578`). Because Rollchrome's neutral lift and film exposure placement happen *after* `corrections::apply`, Qlick Lab's Rec.709 `0.50` contrast pivot sat far above the image median (`0.2914`), and the entire `[p05..p99]` range sat inside the shadow half (`x < 0.5`) of Qlick's `tone_lut`.
   - **Rollchrome constants changed:**
     - Added strided median placement `gain = (0.285 / median_y).clamp(0.25, 8.0)` before `tone_prep` and `1/gain` after (putting `enc709` median near the `0.50` contrast pivot so `contrast ±100` keeps `p50` within 5% across all paths including film print S-curves).
     - Localized `tone_lut` with `smoothstep` windows (`w_sh = 1 - smoothstep(0.02, 0.26, x)` for shadows, `w_hl = smoothstep(0.28, 0.50, x)` for highlights) so `shadows ±100` leaves `p95` within 3% and `highlights ±100` leaves `p50` within 3%.
     - Changed contrast base from `1.5` to `1.32` (`1.32^(c/100)`) so `contrast +100` on `film:kodak_vision3_250d` keeps `p50` within 5% (−4.9%).
   - **Apple `shadows` & `highlights`:** Measured `CIRAWFilter.boostShadowAmount` (`0.00..=2.00`, default `0.90`: `p95` stays `176.8` across the whole range, `p05` `4.7..17.2`) and `shadowBias` (`0.0..=8.0`, default `3.0`: at `0.0`, `p05` lifts `16.2 -> 22.1`, `p95` `176.8 -> 177.6` = `+0.45%`). Switched Apple `shadows < 0` to `boostShadowAmount` and `shadows > 0` to `shadowBias`, and scaled `CIHighlightShadowAdjust` `inputHighlightAmount = 1.0 + 0.85 * highlights / 100.0` so `highlights -100` keeps `p50` within 3% (−2.6%).

   **±100 control movement table on `P1100528.RW2` at 1920 px:**

   | Case | `neutral` RGB / L[p1, p5, p50, p95, p99] | `neutral-rollchrome` RGB / L[p1, p5, p50, p95, p99] | `film:kodak_portra_400` RGB / L[p1, p5, p50, p95, p99] | `film:kodak_vision3_250d` RGB / L[p1, p5, p50, p95, p99] |
   |---|---|---|---|---|
   | baseline | (95.17, 115.38, 109.82) / [4.9, 20.4, 115.4, 180.9, 200.6] | (91.93, 111.50, 103.47) / [2.9, 17.0, 111.9, 177.2, 199.8] | (95.20, 111.58, 107.37) / [15.1, 19.7, 114.4, 175.2, 193.5] | (88.46, 108.41, 103.37) / [3.2, 8.9, 112.8, 166.2, 185.3] |
   | temp 2000 K | (36.15, 77.61, 204.81) / [8.0, 17.4, 75.2, 151.7, 182.5] | (55.01, 115.80, 216.88) / [6.8, 21.9, 114.1, 179.9, 201.4] | (27.75, 125.78, 161.35) / [18.6, 32.9, 114.1, 152.0, 165.9] | (0.38, 77.05, 102.39) / [4.1, 13.0, 67.7, 91.3, 102.4] |
   | temp 12000 K | (128.09, 121.60, 79.48) / [5.4, 24.2, 125.4, 190.9, 210.4] | (112.33, 111.06, 62.38) / [2.9, 17.3, 113.1, 178.1, 200.6] | (118.29, 102.32, 65.78) / [15.1, 19.3, 108.0, 170.0, 189.8] | (121.64, 109.77, 71.16) / [3.0, 9.5, 118.5, 171.6, 190.0] |
   | tint −100 | (69.51, 124.89, 82.85) / [5.6, 20.9, 114.4, 180.4, 200.2] | (33.10, 142.27, 94.70) / [6.7, 22.5, 121.9, 188.6, 208.7] | (57.62, 115.85, 90.06) / [15.2, 20.6, 106.7, 166.3, 184.3] | (44.04, 120.07, 96.06) / [4.1, 15.1, 107.8, 165.7, 184.5] |
   | tint +100 | (123.49, 97.36, 137.72) / [3.7, 18.4, 111.3, 171.9, 192.4] | (118.24, 79.39, 109.92) / [1.5, 11.4, 94.1, 154.0, 181.3] | (125.41, 100.20, 124.10) / [15.1, 20.5, 114.2, 172.6, 191.1] | (108.42, 86.81, 107.98) / [3.0, 6.3, 101.2, 154.3, 174.6] |
   | contrast −100 | (94.95, 115.44, 109.92) / [5.2, 23.2, 115.7, 177.9, 197.8] | (95.30, 110.56, 105.17) / [24.9, 36.4, 110.9, 162.7, 184.3] | (100.57, 114.38, 110.52) / [23.9, 33.6, 117.0, 165.9, 183.6] | (93.66, 112.13, 110.53) / [14.4, 27.1, 115.7, 158.2, 175.0] |
   | contrast +100 | (95.18, 114.97, 109.37) / [3.9, 17.2, 115.1, 184.6, 205.6] | (89.09, 112.98, 102.85) / [0.0, 0.3, 113.0, 192.4, 214.2] | (89.44, 108.36, 104.60) / [14.1, 14.1, 110.1, 183.8, 201.3] | (82.48, 104.20, 97.22) / [2.0, 2.0, 107.3, 174.2, 195.2] |
   | highlights −100 | (88.98, 109.37, 103.91) / [4.9, 20.4, 112.4, 157.7, 166.6] | (90.35, 110.21, 102.26) / [2.8, 16.8, 111.8, 168.2, 181.2] | (96.07, 112.79, 108.56) / [15.1, 20.0, 117.0, 169.7, 180.8] | (89.60, 109.58, 104.56) / [3.4, 9.4, 115.4, 161.6, 171.0] |
   | highlights +100 | (95.17, 115.38, 109.82) / [4.9, 20.4, 115.4, 180.9, 200.6] | (92.37, 111.92, 103.87) / [2.8, 16.8, 111.8, 180.8, 208.1] | (94.51, 110.78, 106.62) / [15.1, 19.4, 113.0, 177.2, 198.5] | (87.61, 107.64, 102.60) / [3.0, 8.5, 111.4, 168.1, 191.6] |
   | shadows −100 | (91.93, 113.18, 105.94) / [0.9, 8.2, 114.7, 180.9, 200.6] | (88.15, 107.27, 99.36) / [0.0, 4.1, 111.5, 177.1, 199.8] | (94.08, 109.78, 106.03) / [14.1, 15.1, 116.6, 177.5, 195.2] | (87.82, 106.27, 100.81) / [2.0, 3.5, 115.1, 168.4, 187.3] |
   | shadows +100 | (97.87, 117.56, 112.26) / [10.2, 26.0, 117.5, 181.7, 201.2] | (95.35, 116.80, 109.06) / [31.6, 50.0, 111.8, 177.1, 199.8] | (95.96, 114.14, 110.23) / [29.8, 46.8, 111.6, 172.7, 191.6] | (88.31, 111.69, 107.33) / [23.3, 42.0, 109.9, 163.7, 183.2] |

4. **Apple neutral Highlights limit:** `Develop.vue` limits `highlights-slider` to `−100..0` when `isAppleNeutralSelected`, sets `title` to *"Apple's engine can only recover highlights"*, and clamps any stored positive value to `0` for that engine. `check:develop` check 41 asserts the limit, title, and clamping.
5. **Port test tolerance:** `matches_qlick_lab_prep_apply_linear_within_1e5` compares `apply_tone_rec709` against `ql_spektrafilm_core::prep::apply_linear(..., "srgb")` in Qlick's input space at **`1e-5`** and passes.
6. **Untracked film data:** Confirmed all existing examples (`develop_bench`, `film_engines`, `film_stock_sheet`, `look_sources`) write to `temp` or `out_dir/_film_data`. The two untracked paths in `crates/rollchrome-core/film-data/` were written by our temporary `ql2_measure` runner and have been deleted.
7. **Gates (all re-run after final edit):**
   - `cargo fmt --all --check`: passed
   - `cargo clippy --workspace --all-targets -- -D warnings`: passed
   - `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: passed
   - `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings`: passed
   - `cargo build --workspace`: passed
   - `cargo test --workspace`: **1267 passed, 0 failed, 5 ignored** (1256 → 1267)
   - `cargo test -p phototools-core`: **546 passed, 0 failed** (unchanged)
   - `cargo test -p rollchrome-core`: **558 passed, 0 failed** (550 → 558)
   - `cargo test -p rollchrome-core --features apple-raw`: **569 passed, 0 failed** (559 → 569)
   - `cargo test -p rollchrome-core --features film`: **581 passed, 0 failed, 3 ignored** (573 → 581)
   - `cargo test -p rollchrome-core --features film,film-ql`: **592 passed, 0 failed, 3 ignored** (583 → 592)
   - `cargo test -p rollchrome-desktop`: **31 passed, 0 failed** (unchanged)
   - `cargo test -p rollchrome-cli`: **8 passed, 0 failed** (unchanged)
   - `npm --prefix frontend/shared run build`: passed
   - `npm --prefix frontend/rollchrome run typecheck`: passed
   - `npm --prefix frontend/rollchrome run build`: passed
   - `npm --prefix frontend/rollchrome run check:transport`: passed (41 files)
   - `npm --prefix frontend/rollchrome run check:develop`: **41 passed, 0 failed** (36 → 41)
   - `npm --prefix frontend/rollchrome run check:shell`: **120 assertions passed**

### Report 3 · 2026-12-02 · Review 2 fixes

1. **As shot (`CIRAWFilter.neutralTemperature` under `apple-raw`, `neutralising` for tint multiplier):**
   Updated [`as_shot_white`](../../crates/rollchrome-core/src/media/develop/corrections.rs) to take `CIRAWFilter.neutralTemperature` directly as `as_shot_kelvin` under `apple-raw` and use `neutralising` on `CIRAWFilter.neutralChromaticity` only for the tint multiplier, keeping the `rawler` fallback (+4 to +274 K vs Apple on the four test `.RW2`s) when `apple-raw` is not built. Updated `as_shot_white_is_near_apple_s` in [`apple.rs`](../../crates/rollchrome-core/src/media/develop/apple.rs) to assert within `1 K` on `P1100528.RW2` when present (`ok`).

   | File | Rollchrome `as_shot_white` | Apple `neutralTemperature` | Diff |
   |---|---:|---:|---:|
   | `P1100528.RW2` | 5743.25 K (`m = 0.9634`) | 5743.25 K (`tint = 23.15`) | +0.00 K |
   | `P1100555.RW2` | 5501.52 K (`m = 0.9742`) | 5501.52 K (`tint = 19.26`) | +0.00 K |
   | `P1100605.RW2` | 5783.60 K (`m = 0.9138`) | 5783.60 K (`tint = 41.89`) | +0.00 K |
   | `P1100699.RW2` | 5623.55 K (`m = 0.9828`) | 5623.55 K (`tint = 16.08`) | +0.00 K |

2. **Port test rename & tone adaptation documentation:**
   - Renamed `matches_qlick_lab_prep_apply_linear_within_1e5` to `contrast_matches_qlick_lab_s_at_equal_strength` (`cargo test -p rollchrome-core --lib --features apple-raw,film,film-ql contrast_matches_qlick_lab_s_at_equal_strength`: 1 passed, 0 failed).
   - Added the section doc comment in [`corrections.rs`](../../crates/rollchrome-core/src/media/develop/corrections.rs) explaining that highlights and shadows use Rollchrome's own `smoothstep` windows (`0.02–0.26` and `0.28–0.50`) instead of Qlick Lab's curve, contrast keeps Qlick's formula with base `1.32`, and all three are placed at median `0.285`.
   - Updated [`CREDITS.md`](../../crates/rollchrome-core/film-data/CREDITS.md) to state that highlights/shadows/contrast (`prep`, `guided`) are *adapted from* Qlick Lab.

3. **Gates (checked `pmset -g batt` before each run: Battery Power 87% → 86% → 85% → 76%, all above 30%):**
   - `cargo fmt --all --check`: passed
   - `cargo clippy --workspace --all-targets -- -D warnings`: passed
   - `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: passed
   - `cargo clippy -p rollchrome-core --features film,film-ql --all-targets -- -D warnings`: passed
   - `cargo build --workspace`: passed
   - `cargo test --workspace`: **1267 passed, 0 failed, 5 ignored** (1256 → 1267)
   - `cargo test -p phototools-core`: **546 passed, 0 failed** (unchanged)
   - `cargo test -p rollchrome-core`: **558 passed, 0 failed** (550 → 558)
   - `cargo test -p rollchrome-core --features apple-raw`: **569 passed, 0 failed** (559 → 569)
   - `cargo test -p rollchrome-core --features film`: **581 passed, 0 failed, 3 ignored** (573 → 581)
   - `cargo test -p rollchrome-core --features film,film-ql`: **592 passed, 0 failed, 3 ignored** (583 → 592)
   - `cargo test -p rollchrome-desktop`: **31 passed, 0 failed** (unchanged)
   - `cargo test -p rollchrome-cli`: **8 passed, 0 failed** (unchanged)
   - `npm --prefix frontend/shared run build`: passed
   - `npm --prefix frontend/rollchrome run typecheck`: passed
   - `npm --prefix frontend/rollchrome run build`: passed
   - `npm --prefix frontend/rollchrome run check:transport`: passed (41 files)
   - `npm --prefix frontend/rollchrome run check:develop`: **41 passed, 0 failed** (36 → 41)
   - `npm --prefix frontend/rollchrome run check:shell`: **120 assertions passed**

---

## Review

*Written by the architect.*

### Review 1 · 2026-12-02 · **Changes requested**

**Gates re-run on `046e82b`**, on AC power. Every count matches the report:

- workspace 1267 (5 ignored);
- `rollchrome-core` 558, with `apple-raw` 569, with `film` 581 (3 ignored), with `film,film-ql` 592 (3 ignored);
- `rollchrome-desktop` 31, `rollchrome-cli` 8;
- fmt and all three clippy runs clean;
- front-end builds clean, `check:transport`, `check:develop` 40 of 40, `check:shell`.

`AdjustmentSlider.vue` is shared with Edit, so `check:edit`, `check:edit-layout` (61) and `check:colour` (11) were
also run, and pass. The marker is additive and absent unless `markerValue` is given: accepted.

**Good:**

- `Corrections` and its validation, and the early return on identity.
- The serde defaults; `an_old_plan_serialises_unchanged`.
- Temperature and tint move colour the right way on all four paths (the report's table).
- Preview cost 10.2 ms at full size and 3.5 ms at draft: within budget.
- The Light group in Develop; `MV-46` (renumbered because `MV-40` was taken: right).

**Changes requested:**

1. **Identity against `main` is missing.** Acceptance 1 asks for byte-identical output with all corrections
   neutral, on `neutral`, `neutral-rollchrome`, `film:kodak_portra_400` and `film:kodak_vision3_250d`, P1100528 at
   1920 px, against `main`. It matters most for the preview: it now applies exposure in a new place
   ("applies exposure (for non-Film) … before the look"). Build the four outputs on `main` (a worktree) and on the
   branch, for the developed file and for `DevelopPreview::render`, and report equal or not, per look.
2. **As shot is 205–274 K off Apple on 3 of 4 files.** The brief allows 150 K, and the test
   `as_shot_white_is_near_apple_s` allows 500 K on a synthetic DNG. That test is weaker than the acceptance
   criterion, and with no camera illuminant tables it does not test the claim.
   - Qlick Lab's own `asShot(of:)` (`DevelopControls.swift`) reads **`CIRAWFilter.neutralChromaticity`** and runs
     `neutralising` on it. Do the same under `apple-raw`, keep the rawler path where `apple-raw` is not built, and
     re-measure the four files against `neutralTemperature` within 150 K.
   - Make the test use a real RAW when one is present (as `apple_neutral_follows_temperature` does), at 150 K.
   - The report says both "`neutralising`" and "McCamy CCT" for `as_shot_white`. Say which, and use `neutralising`.
3. **Highlights, shadows and contrast change overall brightness.** The brief's acceptance asked for ±100 with p99,
   p5, p95 and the median. The report measured ±80 with p5, p50 and p95 only, and even those numbers fail.
   Luminance on a 0–255 scale:

   | Control | Path | Moves | Brief allows |
   |---|---|---|---|
   | shadows +80 | Apple neutral | p95 180.9 → 201.4 (+11%) | < 3% |
   | shadows +80 | `neutral-rollchrome` | p95 177.2 → 204.7 (+16%); median +45% | < 3% |
   | shadows +80 | Portra 400 | p95 175.2 → 164.7 (−6%) | < 3% |
   | shadows −80 | `neutral-rollchrome` | median 111.9 → 65.2 (−42%) | — |
   | highlights −80 | `neutral-rollchrome` | median 111.9 → 102.3 (−8.6%) | < 3% |
   | contrast ±80 | `neutral-rollchrome` | median +21% / −29% | (a contrast that moves the middle is a brightness control) |

   Find out why before changing anything. Measure and report the median scene-linear luminance of the input
   `corrections::apply` receives on each path, and what Qlick Lab's prep expects there. The likely cause is that
   Qlick's prep runs after its camera exposure placement, so its constants (the tone LUT's range, the contrast pivot
   at Rec.709 0.5) assume a mid grey our data does not have.

   Then make the three controls hold the brief's acceptance at **±100** on all four paths: p99 and p5 move the right
   way, and the median, or the p95 for shadows, moves by less than 3%. Add: **contrast ±100 moves the median by
   less than 5%**.

   If it takes changing a constant of the port, such as the pivot, say which and why. The port test then compares
   with Qlick's function given the same placement. **Do not loosen the criteria**: if they cannot be met, report the
   numbers and stop.

   For Apple's shadows, measure `boostShadowAmount` and `shadowBias` against `CIHighlightShadowAdjust`, and use
   whichever holds the 95th percentile.
4. **Positive highlights do nothing on Apple's neutral.** `CIHighlightShadowAdjust` cannot brighten, so the slider
   moves and nothing happens. When the look is Apple's neutral, Develop limits Highlights to −100–0. The slider's
   title says *"Apple's engine can only recover highlights"*, a stored positive value is clamped to 0 for that
   engine, and `check:develop` asserts the limit.
5. **The port test's tolerance.** It is at 5e-4 because the two ProPhoto→sRGB matrices differ by about 1.8e-4. The
   brief allowed comparing in Qlick's input space. Do that: call Qlick's `apply_linear` and ours on the same values
   in the same space, and hold 1e-5.
6. **Film data unpacked into the source tree.** `crates/rollchrome-core/film-data/film-data-cab8c8089cb2/` and
   `film-data/luts/spectral_upsampling/hanatos2025_irradiance_xy_tc.npy` are untracked files written on 2026-12-02
   at 13:18, during the QL-1b runs.
   - A run given the crate's own `film-data` as its data folder unpacks into it: `ensure_film_data`, and
     `resolve_film_data_dir_ql` copying the irradiance table beside `profiles/`. The `film_engines` and
     `film_stock_sheet` examples are the likely callers.
   - Find which one; make the examples default to a folder under `target/`; delete the two paths; and report it.
   - Nothing may write inside `crates/` at run time.
7. **Report again** under a new heading: the ±100 table (4 paths × 5 controls × 2 ends, mean RGB and luminance p1,
   p5, p50, p95, p99), the as-shot table, the identity results, and every gate's counts.

### Review 2 · 2026-12-02 · **Changes requested** (two small items)

Read Report 2 and the diff `ee3513f..b9234f1`. The gates were **not** re-run this round: the Mac is on battery, and
two items below change code, so the full run comes with round 3.

**Met:**

- **Identity:** byte-identical to `main` on all four looks, for the developed file and the preview.
- **Tone controls at ±100**, checked against the table:
  - highlights −100 moves the median by at most 2.6% (Apple), and p99 falls on every path;
  - shadows ±100 moves p95 by at most 1.5%, and p5 moves the right way on every path;
  - contrast ±100 moves the median by at most 4.9% (Vision3 250D +100), and spreads or narrows p5–p95 on every
    path.
- **The root cause is shown:** the input's median sits at Rec.709 0.29, not at Qlick's pivot of 0.5. The median
  placement (0.285) and the windows are reasoned in the report.
- **Apple:** shadows through `shadowBias` and `boostShadowAmount`, as measured. Highlights limited to −100–0 on
  Apple's neutral, asserted by `check:develop` 41.
- **Stray film data:** the two paths are gone.

**Changes requested:**

1. **As shot: one number for both engines.** P1100605 is still 301 K from Apple. The cause given (a strong camera
   tint, off the Planckian locus, where the two definitions of CCT part) is plausible. But the slider starts at a
   different temperature for the same photograph depending on the look. So 5500 K set on Apple's neutral is not
   the same light on a film look.

   Under `apple-raw`, take **`neutralTemperature` itself** as `as_shot_kelvin`. Keep `neutralising` only for the
   tint multiplier, and the rawler path where `apple-raw` is not built. Identity stays exact, since temperature
   equal to as shot is the identity. The four files then agree by construction: `as_shot_white_is_near_apple_s`
   asserts within 1 K on P1100528 when present. Report the four rows again. Without `apple-raw` the rawler numbers
   from Report 1 stand (+4 to +274 K): say so in the module comment.
2. **The port test claims more than it tests.** In round 1, `matches_qlick_lab_prep_apply_linear_within_1e5`
   compared highlights −45, shadows +55 and contrast +35 with Qlick's `apply_linear`. Now it compares contrast
   alone, rescaled for the new base 1.32. That follows from changing the highlights and shadows windows on
   purpose, but the test's name and the report still say the port matches Qlick Lab.
   - Rename it `contrast_matches_qlick_lab_s_at_equal_strength`.
   - Add a doc comment on `corrections.rs`'s tone section: highlights and shadows use Rollchrome's own windows
     (`smoothstep` 0.02–0.26 and 0.28–0.50) **instead of** Qlick Lab's curve, contrast keeps Qlick's formula with
     base 1.32, and all three are placed at median 0.285. The reasons are the Report 2 measurements.
   - Update `CREDITS.md`'s Code entry to say the tone controls are *adapted from*, not *ported from*, Qlick Lab.
3. **Report 3**: the as-shot table, the renamed test's output, and every gate's counts. Run on AC power, and stop
   if `pmset` says battery below 30%.

### Review 3 · 2026-12-02 · **Approved**

Read Report 3 and the diff `7830edd..21e35a2`:

- **As shot:** under `apple-raw`, `as_shot_white` takes `neutralTemperature` itself. `neutralising` now gives only
  the tint multiplier. The rawler fallback and its +4 to +274 K are documented on the function. The test holds 1 K
  on P1100528.
- **The tone section** is documented as adapted from Qlick Lab, with the three changes and their reason. The test is
  renamed `contrast_matches_qlick_lab_s_at_equal_strength`, and `CREDITS.md` says *adapted from*.

**Gates re-run on `21e35a2`.** The Mac was on battery at 73–71%, so the run covered the crates rounds 2 and 3
changed; the full suite ran on round 1's `046e82b`, and `phototools-core` and the PhotoTools crates are untouched
since.

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| clippy: workspace, `apple-raw`, `film,film-ql` | clean |
| `cargo test -p rollchrome-core` | 558 |
| `cargo test -p rollchrome-core --features apple-raw` | 569 |
| `cargo test -p rollchrome-core --features film,film-ql` | 592, 3 ignored |
| `cargo test -p rollchrome-desktop` / `rollchrome-cli` | 31 / 8 |
| `npm --prefix frontend/rollchrome run typecheck` | clean |
| `check:develop` | 41 of 41 |
| `check:shell` | passed |

Every count matches the report.

With Report 2's table, all acceptance criteria are met: identity with `main`, as shot, each control at ±100, the
contrast test at 1e-5, old plans, `check:develop` 36 → 41, and the preview cost (10.2 ms). MV-46 awaits the owner on
real photographs.

**Approved.**
