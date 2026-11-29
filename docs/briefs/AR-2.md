# `AR-2` · Apple's neutral on Develop's screen

> **Status:** briefed
> **Plan:** [`docs/rollchrome/apple-raw-plan.md`](../rollchrome/apple-raw-plan.md), step `AR-2` · **Branch:** `ar-2`,
> cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

*Written by the architect. **Self-contained**: the implementer has none of the architect's context,
so anything not written here does not exist for it.*

### Read first

- `CLAUDE.md`: **Ground rules** (G1: no logic in the desktop crate; G7; G10), **Gates**, **The front-end
  boundary**.
- `AGENTS.md`.
- `docs/rollchrome/apple-raw-plan.md` and `docs/briefs/AR-1.md` (Brief and Review): what AR-1 built.
- `crates/rollchrome-core/src/media/develop/apple.rs` (`develop_apple`, `AppleOptions`, `apple_defaults`).
- `crates/rollchrome-core/src/media/develop/preview.rs` (`DevelopPreview`, `render_with_data_dir`).
- `crates/rollchrome-desktop/src/commands/develop.rs` (`preview_develop_impl`) and `src/lib.rs`
  (`get_or_create_develop_preview_with`, the LRU cache).
- `crates/rollchrome-core/src/tools/develop.rs`: `DevelopItem`, `develop_one`'s Apple branch.
- `frontend/rollchrome/src/views/Develop.vue`: the look picker ("None (neutral)", line ~1211), the noise
  reduction and capture sharpening sliders, `moduleAssignments`.

### Goal

AR-1 made Apple's RAW engine the neutral for **export** and for **Edit**. Develop's **preview** still shows
Rollchrome's neutral, so what the owner sees while choosing is not what is written. And the screen offers one
"None (neutral)", while the owner asked for **both neutrals to be selectable**: Apple's (the default) and
Rollchrome's. Develop's noise reduction and sharpening sliders also mean Rollchrome's processing; on Apple's
neutral they must mean Apple's, starting from Apple's own values for that photograph, so that untouched sliders
give exactly what Photomator shows.

### Change

**1. Core, an Apple preview, `media/develop/apple.rs`** (same `cfg` as the module):
- `pub fn render_apple_preview(raw: &[u8], options: &AppleOptions, max_edge: u32, draft: bool) -> Result<Rendered, Error>`:
  upright (the preview is shown as the eye sees it, unlike `develop_apple`), long edge `max_edge`, JPEG
  quality 90, sRGB, like `DevelopPreview`'s output. Use `CIRAWFilter`'s `scaleFactor` so Core Image decodes at
  the preview's size rather than full size and downscaling after; with `draft`, also `setDraftModeEnabled(true)`.
- It reads the RAW anew each call; the desktop caches the **bytes**, not a filter (Objective-C objects are not
  `Send`, and the filter is cheap to make: AR-0 developed a full 12 MP file in about 250 ms).

**2. Core, the sliders on Apple's neutral, `tools/develop.rs`:**
- `DevelopItem` gains `#[serde(default)] pub apple_noise_reduction: Option<f32>` and
  `#[serde(default)] pub apple_sharpness: Option<f32>`, both 0–100 in the UI's units, `None` = Apple's default
  for the file. Doc comments say they apply only to the Apple neutral; the existing `noise_reduction` and
  `capture_sharpening` keep meaning Rollchrome's.
- `develop_one`'s Apple branch passes them to `AppleOptions` divided by 100 (Apple's amounts are 0–1).
- `pub fn apple_neutral_defaults(raw: &[u8]) -> Option<(f32, f32)>` in `tools::develop` (or reuse
  `apple_defaults` through a thin function that is `None` off macOS), giving Apple's noise reduction and
  sharpness × 100, so the desktop never needs a `cfg` of its own.

**3. Desktop, routing only (G1):**
- `preview_develop_impl`: when the resolved look is `Neutral { engine: Apple }`, call `render_apple_preview` with
  the exposure, lens correction and the two new optional values (new optional command arguments
  `apple_noise_reduction`, `apple_sharpness`), using bytes from a small LRU cache of RAW bytes (8 entries, like
  the existing one). Every other look keeps today's path.
- A new command `develop_neutral_defaults(folder, name) -> Option<{ noise_reduction, sharpness }>`, resolving the
  path against the roots (G6) like `preview_develop` does.

**4. Front end, `frontend/rollchrome/src/views/Develop.vue` (and its API types / stub API):**
- The picker's first group becomes two options: **"Neutral (Apple)"** (sends `neutral`, the default for an
  unassigned photograph, as "None (neutral)" was) and **"Neutral (Rollchrome)"** (sends `neutral-rollchrome`).
  Update the file's header comment that describes the picker.
- When the selected photographs' look is Apple's neutral, the Noise reduction and Capture sharpening sliders
  edit `apple_noise_reduction` / `apple_sharpness`. Until the owner moves them they show Apple's values from
  `develop_neutral_defaults` and send `null`; once moved, they send the value. A small "Apple" tag beside the
  two slider labels says whose processing they drive. On every other look they behave exactly as today.
- The preview request passes the two values.

**5. Checks, `frontend/rollchrome/scripts/check-develop.mjs` and the develop harness's stub API:** the stub
answers `develop_neutral_defaults` (e.g. 50 and 40). Assert: the picker offers both neutrals with Apple's
selected by default; on Apple's neutral the sliders show the stub's defaults and the plan's items carry `null`
for them until moved, then the moved value; on Rollchrome's neutral the sliders show today's defaults (25 and
the sharpening default) and drive `noise_reduction` / `capture_sharpening`.

**6. A timing example**, macOS only, `crates/rollchrome-core/examples/apple_preview_bench.rs`: renders the
preview of each RAW given, draft and full, 5 times each, and prints the median ms.

### Do not touch

- The LUT looks, film simulations and their preview path (AR-3).
- `develop_apple`'s export behaviour, the calibrations, Rollchrome's neutral.
- Edit and Batch screens.

### Acceptance

- [ ] On the owner's RW2s (`~/Desktop/Revelar/IN`, read-only), `apple_preview_bench` medians reported for
  P1100528, P1100556 and P1100560: **draft ≤ 150 ms, full preview ≤ 400 ms** on this Mac. If not met, report and
  stop.
- [ ] A preview with untouched sliders equals the export's look: render P1100556's full preview and the
  `apple_neutral` export downscaled to the same size; mean difference ≤ 2 / 255 (JPEG on both sides). Report it.
- [ ] Portrait previews upright (P1100528).
- [ ] Rollchrome's neutral, the LUT looks and the film looks preview exactly as before (`check:develop`'s
  existing assertions unchanged and passing).
- [ ] New Rust tests (macOS + `apple-raw`): `an_apple_preview_fits_the_long_edge_it_was_given`;
  `an_apple_preview_is_upright`; `apple_s_noise_reduction_and_sharpness_reach_the_export_when_set`. Desktop:
  `a_preview_of_apple_s_neutral_uses_apple_s_engine` (or the nearest testable claim, explained).
- [ ] Counts: every test accounted for, before → after, for each gate below; `check:develop` 34 → more.

### Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace                                # 1241 → ? (5 ignored)
cargo test -p rollchrome-core                         # 549 → ?
cargo test -p rollchrome-core --features apple-raw    # 553 → ?
cargo test -p rollchrome-core --features film         # 574 → ?
cargo test -p rollchrome-desktop                      # 30 → ?
npm --prefix frontend/shared run build
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
npm --prefix frontend/rollchrome run check:develop    # 34 → more
npm --prefix frontend/rollchrome run check:strip
npm --prefix frontend/rollchrome run check:shell
```

**Battery rule:** before any run longer than a minute, `pmset -g batt | head -1`; on battery and below 20%,
stop and ask.

### Report back

In **Report** below: what you did, file by file; anything that deviates, and why; every gate's actual output
with counts before and after; the timing medians; the preview-versus-export difference; a screenshot of the
picker and of the sliders on Apple's neutral; anything you could not verify. Do not tick the acceptance boxes
above; the review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect.*
