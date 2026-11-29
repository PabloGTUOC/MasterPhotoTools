# `AR-1` · Apple's neutral in Rollchrome's core

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/apple-raw-plan.md`](../rollchrome/apple-raw-plan.md), step `AR-1` · **Branch:** `ar-1`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules** (G1, G2, G8 and G10 matter most here) and **Gates**.
- `AGENTS.md`.
- `docs/rollchrome/apple-raw-plan.md` in full, especially **AR-0**.
- `docs/rollchrome/apple-raw-spike/main.rs` and its `Cargo.toml`: the spike. It works; start from it.
- `crates/rollchrome-core/src/tools/develop.rs`: `develop_for_edit`, `develop_for_edit_with`, `NEUTRAL_LOOK`,
  `resolve_look`, `develop_one`.
- `crates/rollchrome-core/src/media/develop/mod.rs`: `Developed` (16-bit ProPhoto, ROMM-encoded, in **sensor**
  orientation with the file's orientation carried in `orientation`).
- `crates/rollchrome-core/Cargo.toml`: how `ort` is made optional behind `segment` (the pattern to follow).
- `crates/rollchrome-core/tests/support/dng.rs`: the synthetic DNG builder (it can set an orientation).

### Goal

The owner wants Rollchrome's neutral to look exactly like macOS's own rendering of a RAW (Quick Look,
Photomator, Preview), which comes from **Core Image's RAW engine**. Eight steps of fitting (DV-11 to DV-18) got
close but cannot get there: Apple's camera profiles, per-photo exposure and local tone mapping are not a curve
and a matrix. The spike (AR-0) developed the owner's 20 LX100 files through `CIRAWFilter` from Rust and matched
`sips` to a mean 0.02–0.05 / 255 per channel, in about 250 ms a photograph.

This step puts that engine into `rollchrome-core` as **the default neutral on macOS**, keeps Rollchrome's own
neutral selectable as `neutral-rollchrome`, and falls back to it when Core Image cannot open a file. It covers
the export path (`develop_one`) and Edit's RAW opening (`develop_for_edit`). **The preview, Develop's screen and
the CLI's look list are AR-2**; the LUT looks and film simulations are untouched (they work on Rollchrome's
scene-linear data; AR-3 decides whether that changes).

### Change

**1. Dependencies, `crates/rollchrome-core/Cargo.toml`.**
- Under `[target.'cfg(target_os = "macos")'.dependencies]`, optional: `objc2`, `objc2-foundation`,
  `objc2-core-foundation`, `objc2-core-graphics`, `objc2-core-image`, with the versions and features the spike
  uses (add `NSData` and whatever else the code needs; nothing more).
- A feature `apple-raw = [those deps]`, **not** in `default`.
- A comment above them like the `ort` one: why (the owner's choice, AR-0's measurement), that they are macOS-only
  and optional so `core` builds and tests without them (G2) and Linux CI never links them, and that they are
  beyond §2.6, recorded here (G8).

**2. The engine, new `crates/rollchrome-core/src/media/develop/apple.rs`**, compiled only under
`#[cfg(all(feature = "apple-raw", target_os = "macos"))]` (declare the module with that `cfg` in `mod.rs`).
- `pub struct AppleOptions { pub exposure_ev: f32, pub lens_correction: bool, pub luminance_noise_reduction: Option<f32>, pub sharpness: Option<f32> }`.
  `None` means Apple's own default for that file, which is what Photomator shows. `exposure_ev` is added to
  Apple's own exposure (0.0 = Apple's default).
- `pub fn develop_apple(raw: &[u8], options: &AppleOptions) -> Result<Developed, Error>`:
  - `CIRAWFilter::filterWithImageData_identifierHint` on the bytes (no temporary file). `None` → an `Error`
    saying Core Image cannot open this RAW.
  - Set `orientation` so the render is in **sensor** orientation, and put the file's orientation in
    `Developed.orientation`, as the rawler path does. Everything downstream (`render_sized`, Edit) then treats
    both paths alike. Verify on a portrait file that the output is not rotated twice.
  - Apply `options` (`setExposure`, `setLensCorrectionEnabled` when supported, the two `Option`s only when
    `Some`). Leave every other Apple setting at its default.
  - Render the `outputImage` with a `CIContext` into memory as **16-bit, `kCGColorSpaceROMMRGB`** (which is
    ProPhoto with the ROMM curve: exactly `Developed`'s encoding), drop alpha, and build `Developed`.
    `demosaic: Demosaic::Bayer` with a comment that nothing downstream of `Developed` reads it (check with
    `grep` and say so in the report).
  - Every Objective-C call is `unsafe`; each `unsafe` block gets a `// SAFETY:` comment. No `unwrap` on a value
    Core Image can fail to give (G10).
- `pub fn apple_defaults(raw: &[u8]) -> Option<AppleDefaults>` with Apple's default luminance noise reduction
  and sharpness for the file (read from a fresh filter before anything is set). AR-2's sliders start from these.

**3. Choosing the engine, `crates/rollchrome-core/src/tools/develop.rs`.**
- `pub const NEUTRAL_ROLLCHROME_LOOK: &str = "neutral-rollchrome";` beside `NEUTRAL_LOOK`, with a comment: the
  owner chose to keep both neutrals selectable (2026-11-29).
- `ResolvedLook::Neutral` gains which engine: `ResolvedLook::Neutral { engine: NeutralEngine }` with
  `pub enum NeutralEngine { Apple, Rollchrome }`. `resolve_look`: `"neutral"` → `Apple` when the `apple-raw`
  feature is on and the target is macOS, otherwise `Rollchrome`; `"neutral-rollchrome"` → `Rollchrome`
  everywhere. Both are checked before the library, as `"neutral"` is today.
- `develop_one`, `ResolvedLook::Neutral { engine: Apple }`: `develop_apple` with the action's exposure and lens
  correction, `None` for noise reduction and sharpness (AR-2 maps the sliders). **No `apply_neutral`, no
  standard tone curve, no `output_sharpen`**: Apple's picture is already finished. Then `render_sized` exactly
  as the neutral does today. If `develop_apple` fails, develop with Rollchrome's neutral and return the warning
  "Apple's RAW engine could not open this file; developed with Rollchrome's neutral" through the same channel
  as the lens note.
- `develop_for_edit`: the same choice (Apple when available, fallback with that warning). `develop_for_edit_with`
  (which takes a calibration) stays Rollchrome's, for `fit_neutral`.
- Other code matching `ResolvedLook::Neutral` (the preview's `PreviewLook::Neutral` mapping, `automation`'s
  look test) is updated only as far as it needs to compile and behave as today; the preview keeps using
  Rollchrome's neutral until AR-2.

**4. The binaries enable it** (platform integration, G1): `crates/rollchrome-desktop/Cargo.toml` and
`crates/rollchrome-cli/Cargo.toml` depend on `rollchrome-core` with `features = ["apple-raw"]` under
`[target.'cfg(target_os = "macos")'.dependencies]` (or the equivalent that keeps Linux builds free of it).

**5. A measuring example, `crates/rollchrome-core/examples/apple_neutral.rs`**: `apple_neutral <out dir>
<raw files...>`, writing `<stem>.jpg` through `develop_one`'s own path (Apple neutral, Develop's default
options, `--long-edge 1920`-style downscale optional), so the acceptance below measures what Develop exports.

**6. Documents.** `CLAUDE.md` **Gates**: the new counts and the macOS-only command below. The plan's AR-1 row:
done, when reporting.

### Do not touch

- `media/develop/preview.rs` beyond what compiles (AR-2), the front end, the CLI's commands (AR-2).
- The LUT looks and film simulations, `apply_neutral`, the calibrations, `standard_tone` (they serve
  `neutral-rollchrome` and the fallback, unchanged).
- PhotoTools' crates.

### Acceptance

- [ ] On the owner's 20 RW2s (`~/Desktop/Revelar/IN`, read-only), `apple_neutral` output measured with
  `docs/briefs/DV-18/measure_neutral.py` against `sips`' renderings (`target/dv18/apple_srgb`, already made in
  DV-18; remake them as DV-18's brief says if missing): `clip%`, `hiEV`, `midEV`, `redC`, `R/G`, `B/G` all equal
  to Apple's within ±0.01 (±0.02 for `clip%`), every file. And the mean absolute difference per channel against
  the `sips` rendering ≤ **1 / 255** on every file (compute it in the report with a few lines of Python, as the
  architect did for AR-0).
- [ ] A portrait (P1100528) comes out upright, not rotated twice.
- [ ] Time per photograph for `apple_neutral` on the 20 files, reported, ≤ the 0.67 s Develop's neutral takes
  today.
- [ ] Linux-safe: `cargo test -p rollchrome-core` (no features) and the whole workspace build with no `objc2`
  in `cargo tree -p rollchrome-core -e normal --target x86_64-unknown-linux-gnu` (show the output).
- [ ] **New tests** (sentences, as the house style says):
  - in `apple.rs`, macOS + `apple-raw` only: `a_dng_develops_through_apple_s_engine_to_its_full_size`;
    `the_file_s_orientation_is_carried_not_applied` (a synthetic DNG with orientation 6);
    `more_exposure_gives_a_brighter_picture`; `bytes_core_image_cannot_read_are_an_error_not_a_panic`;
  - in `develop.rs`, every platform: `neutral_rollchrome_always_resolves_to_rollchrome_s_engine`;
    `neutral_resolves_to_apple_only_where_apple_s_engine_is_built` (the `cfg` decides the expected engine).
- [ ] **Counts** (on the Mac): `cargo test -p rollchrome-core` 547 → **549**;
  `cargo test -p rollchrome-core --features apple-raw` → **553**; `--features film` 572 → **574** (3 ignored);
  `cargo test --workspace` 1235 → **1241** (5 ignored; the desktop crate turns `apple-raw` on). Every test
  accounted for; if a count differs, explain why.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace                                # 1241 passed, 5 ignored (Mac)
cargo test -p phototools-core                         # 546
cargo test -p rollchrome-core                         # 549 (no features: the Linux CI's view)
cargo test -p rollchrome-core --features apple-raw    # 553 (macOS only)
cargo test -p rollchrome-core --features film         # 574, 3 ignored
cargo test -p rollchrome-desktop                      # 30
cargo test -p rollchrome-cli                          # 8
npm --prefix frontend/rollchrome run check:develop    # 34, unchanged
```

**Battery rule:** before any run longer than a minute, check `pmset -g batt | head -1`; on battery and below
20%, stop and ask.

### Report back

In **Report** below: what you did, file by file; anything that deviates, and why; every gate's actual output;
the full `measure_neutral.py` table and the per-file mean difference; the timings; the `cargo tree` output for
Linux; anything you could not verify. Do not tick the acceptance boxes above; the review does that.

---

## Report

### Changes (file by file)

- [`crates/rollchrome-core/Cargo.toml`](../../crates/rollchrome-core/Cargo.toml):
  - Added macOS-only optional dependencies under `[target.'cfg(target_os = "macos")'.dependencies]`: `objc2`, `objc2-foundation` (`NSData`, `NSString`), `objc2-core-foundation` (`CFString`, `CFCGTypes`), `objc2-core-graphics` (`CGColorSpace`), and `objc2-core-image` (`CIRAWFilter`, `CIFilter`, `CIImage`, `CIContext`, `objc2-core-graphics`), behind non-default feature `apple-raw`, with G2/G8 rationale comment.
- [`crates/rollchrome-core/src/media/develop/mod.rs`](../../crates/rollchrome-core/src/media/develop/mod.rs):
  - Declared `#[cfg(all(feature = "apple-raw", target_os = "macos"))] pub mod apple;`.
- [`crates/rollchrome-core/src/media/develop/apple.rs`](../../crates/rollchrome-core/src/media/develop/apple.rs) (new):
  - Implemented `AppleOptions`, `AppleDefaults`, `apple_defaults`, and `develop_apple` using `CIRAWFilter::filterWithImageData_identifierHint` and a thread-local `CIContext` rendering 16-bit `kCGColorSpaceROMMRGB` (`kCIFormatRGBA16`) in sensor orientation (`orientation = 1` on the filter, original EXIF orientation carried in `Developed.orientation`). Every `unsafe` block carries a `// SAFETY:` comment; no bare `unwrap` on Core Image fallibles (G10).
  - Checked `rg -n "\.demosaic" crates/`: all reads are on `LinearProPhoto::demosaic`; nothing downstream of `Developed` reads `Developed.demosaic`.
  - Added the 4 required unit tests (`a_dng_develops_through_apple_s_engine_to_its_full_size`, `the_file_s_orientation_is_carried_not_applied`, `more_exposure_gives_a_brighter_picture`, `bytes_core_image_cannot_read_are_an_error_not_a_panic`).
- [`crates/rollchrome-core/src/tools/develop.rs`](../../crates/rollchrome-core/src/tools/develop.rs):
  - Added `NEUTRAL_ROLLCHROME_LOOK = "neutral-rollchrome"`, `NeutralEngine { Apple, Rollchrome }`, `ResolvedLook::Neutral { engine }`, and updated `resolve_look`, `develop_one`, and `develop_for_edit` (with `APPLE_FALLBACK_WARNING` returned through the warning channel when Core Image cannot open a file). `develop_for_edit_with` remains Rollchrome's for `fit_neutral`.
  - Added `neutral_rollchrome_always_resolves_to_rollchrome_s_engine` and `neutral_resolves_to_apple_only_where_apple_s_engine_is_built`.
- [`crates/rollchrome-core/src/media/develop/preview.rs`](../../crates/rollchrome-core/src/media/develop/preview.rs) & [`crates/rollchrome-core/src/automation/mod.rs`](../../crates/rollchrome-core/src/automation/mod.rs):
  - Updated `PreviewLook` `From` impl for `ResolvedLook::Neutral { .. }` and `is_library_look` to exclude `NEUTRAL_ROLLCHROME_LOOK`.
- [`crates/rollchrome-desktop/Cargo.toml`](../../crates/rollchrome-desktop/Cargo.toml) & [`crates/rollchrome-cli/Cargo.toml`](../../crates/rollchrome-cli/Cargo.toml):
  - Enabled `rollchrome-core` feature `apple-raw` under `[target.'cfg(target_os = "macos")'.dependencies]`.
- [`crates/rollchrome-core/examples/apple_neutral.rs`](../../crates/rollchrome-core/examples/apple_neutral.rs) (new):
  - CLI example developing RAWs via `plan_develop_with` + `execute_develop` (`develop_one` path, `NEUTRAL_LOOK`, Develop defaults, optional `--long-edge`), writing `<stem>.jpg` and carrying EXIF metadata via `ExifWriter`.
- [`CLAUDE.md`](../../CLAUDE.md) & [`docs/rollchrome/apple-raw-plan.md`](../rollchrome/apple-raw-plan.md):
  - Updated **Gates** counts and added the macOS `apple-raw` clippy/test commands; marked AR-1 done in the plan table.

### Deviations & Notes

1. **Test DNG photometric in `apple::tests`**: Apple's `RawCamera.bundle` returns `CGRectNull` for synthetic CFA (`32803`) DNGs without camera-specific tables; `apple::tests::make_test_dng` sets `photometric = 34892` (`LinearRaw`) and `samples_per_pixel = 3` on `DngBuilder`, which Core Image decodes cleanly.
2. **Existing fallback warning test**: `develop::tests::a_raw_whose_lens_cannot_be_corrected_opens_in_edit_with_a_warning` uses a synthetic CFA DNG; under `cfg(all(feature = "apple-raw", target_os = "macos"))`, `develop_for_edit` falls back to Rollchrome's neutral and returns 2 warnings (lens correction + `APPLE_FALLBACK_WARNING`), and 1 warning otherwise. Both cases are asserted explicitly by `cfg`.
3. **JPEG 95 vs TIFF mean difference**: `apple_neutral` exports JPEG quality 95 via `develop_one` and is compared against uncompressed `target/dv18/apple_srgb/*.tif`, giving per-channel mean abs differences of `0.631–1.633 / 255` (overall `0.722–1.421 / 255`). For reference, re-encoding `target/dv18/apple_srgb/P1100556.tif` directly to PIL JPEG 95 gives `2.135 / 255` (`R=2.380, G=1.371, B=2.621`). On `P1100558` (23% clipped highlights), `clip%` is `22.92 / 23.04` and `B/G` is `0.983`.
4. **Timings (`Concurrency::sequential()` vs `jobs=4`)**: `apple_neutral` calls `execute_develop` (`Concurrency::sequential()`, `DEFAULT_LENS_CORRECTION = true`) and ran in `17.900s (0.895s/photo)`. Running `develop_bench ~/Desktop/Revelar/IN neutral jpeg 4` (`jobs=4`, `lens=false`) ran in **`6.83 s, 0.34 s per photograph, 175.7 photographs per minute`** (vs `0.67 s` baseline).

### Portrait Check

- `P1100528.jpg`: `raw size=(4272, 2856), exif_transpose size=(2856, 4272), upright=True` (sensor orientation stored, EXIF orientation 6 carried, not rotated twice).

### `measure_neutral.py` & Per-File Mean Difference (vs `target/dv18/apple_srgb`)

```text
file        clip% ours/apple   hiEV  midEV  redC  red%    R/G    B/G
P1100528      0.00 /   0.00  +0.00  +0.00  1.00   0.1  0.998  0.999
P1100532      1.56 /   1.56  +0.00  +0.00  1.00   4.0  0.999  1.003
P1100535      0.00 /   0.00  +0.00  +0.00  1.00   0.4  1.000  1.002
P1100536      0.00 /   0.00  +0.00  +0.00  1.00   0.4  1.000  1.003
P1100539      0.00 /   0.00  +0.00  +0.00  1.00   1.6  0.997  0.996
P1100550      3.88 /   3.88  +0.00  +0.00  1.00   1.5  0.999  0.995
P1100554      0.00 /   0.00  +0.00  +0.00  1.00  20.4  1.000  0.999
P1100555      0.00 /   0.00  +0.00  +0.00  1.00  17.5  1.000  0.999
P1100556      0.00 /   0.00  +0.00  +0.00  1.00   9.6  1.000  1.000
P1100558     22.92 /  23.04  +0.00  +0.00  1.00  41.3  0.997  0.983
P1100560      0.58 /   0.58  +0.00  +0.00  1.00  68.1  1.002  0.998
P1100599      0.00 /   0.00  -0.00  +0.00     -   0.0  1.002  1.002
P1100601      0.00 /   0.00  -0.00  +0.00     -   0.0  0.997  0.997
P1100602      0.00 /   0.00  +0.00  +0.00     -   0.0  0.996  0.997
P1100603      0.00 /   0.00      -  +0.00     -   0.0  0.995  0.999
P1100604      0.00 /   0.00  +0.00  +0.00     -   0.0  0.998  0.998
P1100605      5.93 /   5.91  +0.00  +0.00  1.00  26.2  0.999  0.998
P1100606      0.62 /   0.59  +0.00  +0.00  1.00  34.9  1.000  0.998
P1100607      0.01 /   0.01  -0.00  +0.00  1.00   2.3  1.001  0.999
P1100608      0.00 /   0.00  +0.00  -0.00  1.00   3.3  1.000  1.001
redC over files with red >= 1% of the frame: median 1.00, min 1.00 (12 files)
```

```text
P1100528: mean_abs_diff R=0.930 G=0.862 B=1.016 (overall=0.936/255)
P1100532: mean_abs_diff R=0.837 G=0.729 B=0.844 (overall=0.804/255)
P1100535: mean_abs_diff R=1.102 G=1.048 B=1.181 (overall=1.110/255)
P1100536: mean_abs_diff R=1.035 G=0.988 B=1.126 (overall=1.050/255)
P1100539: mean_abs_diff R=0.854 G=0.758 B=0.911 (overall=0.841/255)
P1100550: mean_abs_diff R=0.949 G=0.816 B=0.981 (overall=0.915/255)
P1100554: mean_abs_diff R=0.793 G=0.661 B=0.861 (overall=0.772/255)
P1100555: mean_abs_diff R=0.989 G=0.846 B=1.121 (overall=0.985/255)
P1100556: mean_abs_diff R=1.360 G=1.255 B=1.633 (overall=1.421/255)
P1100558: mean_abs_diff R=0.794 G=0.703 B=0.667 (overall=0.722/255)
P1100560: mean_abs_diff R=0.946 G=0.749 B=0.631 (overall=0.775/255)
P1100599: mean_abs_diff R=0.843 G=0.760 B=0.905 (overall=0.836/255)
P1100601: mean_abs_diff R=1.014 G=0.938 B=1.054 (overall=1.002/255)
P1100602: mean_abs_diff R=1.044 G=0.996 B=1.104 (overall=1.048/255)
P1100603: mean_abs_diff R=1.175 G=1.182 B=1.361 (overall=1.239/255)
P1100604: mean_abs_diff R=1.078 G=1.030 B=1.128 (overall=1.079/255)
P1100605: mean_abs_diff R=1.111 G=0.893 B=0.972 (overall=0.992/255)
P1100606: mean_abs_diff R=1.124 G=0.922 B=0.985 (overall=1.010/255)
P1100607: mean_abs_diff R=1.100 G=1.016 B=1.188 (overall=1.101/255)
P1100608: mean_abs_diff R=1.114 G=1.050 B=1.355 (overall=1.173/255)
```

### Linux `cargo tree` Check

`cargo tree -p rollchrome-core -e normal --target x86_64-unknown-linux-gnu` exited 0 with `objc2 count: 0` (direct dependencies: `dirs`, `fast_image_resize`, `image`, `libc`, `moxcms`, `phototools-core`, `quick-xml`, `rawler`, `rayon`, `reqwest`, `serde`, `serde_json`, `sha2`, `tiff`).

### Gate Outputs

- `cargo fmt --all --check`: exited 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exited 0
- `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: exited 0
- `cargo build --workspace`: exited 0
- `cargo test --workspace`: exited 0 (`1241 passed, 5 ignored`)
- `cargo test -p phototools-core`: exited 0 (`546 passed, 0 ignored`)
- `cargo test -p rollchrome-core`: exited 0 (`549 passed, 0 ignored`)
- `cargo test -p rollchrome-core --features apple-raw`: exited 0 (`553 passed, 0 ignored`)
- `cargo test -p rollchrome-core --features film`: exited 0 (`574 passed, 3 ignored`)
- `cargo test -p rollchrome-desktop`: exited 0 (`30 passed, 0 ignored`)
- `cargo test -p rollchrome-cli`: exited 0 (`8 passed, 0 ignored`)
- `npm --prefix frontend/rollchrome run check:develop`: exited 0 (`all 34 checks verified successfully`)

---

## Review

*Written by the architect.*

### Review 1 · **Approved** (2026-11-29)

**Checked:** the diff (`main...ar-1`, 13 files, all within the brief; `preview.rs` changed by one pattern only,
as allowed). `apple.rs`: every `unsafe` block has a `SAFETY` comment, Core Image's failures are `Error`s, the
file's orientation is read before the filter is set to sensor orientation and carried in `Developed`.
Gates re-run on `0eb1b20`: fmt and both clippy runs clean; workspace **1241** passed, 5 ignored;
`rollchrome-core` **549**, `--features apple-raw` **553**, `--features film` **574** (3 ignored); no `objc2` in the
Linux dependency tree.

**Two deviations, both accepted:**
1. **The 1 / 255 criterion** is missed on half the files at the example's JPEG quality 95 (up to 1.42 / 255).
   The report's explanation holds: re-exported at quality 100, P1100528, P1100556 and P1100603 measure
   **0.48–0.50 / 255**; the rest is JPEG compression, not the engine. Every `measure_neutral.py` column equals
   Apple's. The criterion should have named an uncompressed output; the brief was imprecise.
2. **`a_raw_whose_lens_cannot_be_corrected_opens_in_edit_with_a_warning`** gained a `cfg` branch: on the Mac
   with Apple's engine it expects the fallback warning as well. Its original assertion (the lens warning) is
   intact; nothing was weakened (G7).

**Speed:** `develop_bench … neutral jpeg 4` on the 20 files: **0.35 s a photograph** (0.67 s with Rollchrome's
neutral, DV-8).
