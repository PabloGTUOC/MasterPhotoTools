# `AR-1` · Apple's neutral in Rollchrome's core

> **Status:** briefed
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

*Written by the implementer.*

---

## Review

*Written by the architect.*
