# `AR-2` · Apple's neutral on Develop's screen

> **Status:** **approved**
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

### Changes (file by file)

- [`crates/rollchrome-core/src/media/develop/apple.rs`](../../crates/rollchrome-core/src/media/develop/apple.rs):
  - Added `render_apple_preview(raw, options, max_edge, draft) -> Result<Rendered, Error>`, rendering upright 8-bit sRGB JPEG (quality 90) via `CIRAWFilter` and a shared thread-local `CIContext` (`with_ci_context`). Draft previews use `scaleFactor` + `setDraftModeEnabled(true)`; full previews decode at full sensor resolution and downscale with `fast_image_resize` (`Lanczos3`) via `downscaled_size` so local tone mapping and sharpening match export.
  - Added `an_apple_preview_fits_the_long_edge_it_was_given` and `an_apple_preview_is_upright`.
- [`crates/rollchrome-core/src/tools/develop.rs`](../../crates/rollchrome-core/src/tools/develop.rs):
  - Added `apple_noise_reduction: Option<f32>` and `apple_sharpness: Option<f32>` (0–100, `None` = Apple's default) to `DevelopItem` and `DevelopAction`, wired into `plan_develop_with` and `develop_one`'s Apple branch (`apple_options_for_action`).
  - Added `apple_neutral_defaults(raw)` and `render_apple_neutral_preview(...)` so `rollchrome-desktop` needs no `cfg(feature = "apple-raw")` of its own.
  - Added `apple_s_noise_reduction_and_sharpness_reach_the_export_when_set`.
- [`crates/rollchrome-core/examples/apple_preview_bench.rs`](../../crates/rollchrome-core/examples/apple_preview_bench.rs) & [`crates/rollchrome-core/Cargo.toml`](../../crates/rollchrome-core/Cargo.toml):
  - Added macOS `apple_preview_bench` example (5 iterations each for draft 800 px and full 1600 px, reporting medians; optional `--save <dir>`).
- [`crates/rollchrome-desktop/src/lib.rs`](../../crates/rollchrome-desktop/src/lib.rs), [`src/commands/develop.rs`](../../crates/rollchrome-desktop/src/commands/develop.rs), [`src/main.rs`](../../crates/rollchrome-desktop/src/main.rs), [`tests/develop_desktop.rs`](../../crates/rollchrome-desktop/tests/develop_desktop.rs):
  - Added 8-entry LRU `raw_bytes_cache` (`get_or_read_raw_bytes`), `develop_neutral_defaults` command (G6-checked via `resolve_input`), `apple_noise_reduction` / `apple_sharpness` arguments on `preview_develop`, routing `Neutral { engine: Apple }` to `render_apple_neutral_preview` with fallback to `DevelopPreview`.
  - Added `a_preview_of_apple_s_neutral_uses_apple_s_engine`.
- [`frontend/rollchrome/src/developState.ts`](../../frontend/rollchrome/src/developState.ts), [`src/api.ts`](../../frontend/rollchrome/src/api.ts), [`src/components/AdjustmentSlider.vue`](../../frontend/rollchrome/src/components/AdjustmentSlider.vue), [`src/views/Develop.vue`](../../frontend/rollchrome/src/views/Develop.vue):
  - Added `Neutral (Apple)` (default, sends `neutral`) and `Neutral (Rollchrome)` (`neutral-rollchrome`) to the `Neutral` optgroup.
  - When Apple's neutral is selected, Noise reduction and Capture sharpening show an `Apple` tag and default to `developNeutralDefaults`, sending `null` in `DevelopItem` until moved and driving `apple_noise_reduction` / `apple_sharpness` once moved.
- [`frontend/rollchrome/scripts/develop-harness/stub-api.ts`](../../frontend/rollchrome/scripts/develop-harness/stub-api.ts) & [`scripts/check-develop.mjs`](../../frontend/rollchrome/scripts/check-develop.mjs):
  - Stub returns `{ noise_reduction: 50, sharpness: 40 }` for `developNeutralDefaults`; added check 35 asserting both neutral options, default selection, `Apple` tags, stub defaults, `null` until moved, moved values in preview & dry run, and Rollchrome neutral behavior.
- Updated `DevelopItem` struct literals across `rollchrome-core` and `rollchrome-desktop` tests/examples, and updated [`CLAUDE.md`](../../CLAUDE.md) and [`docs/rollchrome/apple-raw-plan.md`](../rollchrome/apple-raw-plan.md).

### Deviations & Notes

1. **Full preview downscaling vs `scaleFactor`**: With `CIRAWFilter`'s `scaleFactor` on full previews (`draft = false`), `P1100556` measured `6.530 / 255` against `apple_neutral --long-edge 1600` (including a 1 px width rounding difference `1070` vs `1069` and reduced-scale tone mapping). Decoding full resolution when `draft == false` and downscaling with `fast_image_resize` (`Lanczos3`) keeps `full` medians well under `400 ms` (`193.1–336.7 ms`) and matches dimensions (`1069x1600`), while `draft == true` still uses `scaleFactor` + `setDraftModeEnabled(true)`.
2. **Preview-versus-export mean difference on `P1100556`**: `target/ar2/preview/P1100556-full.jpg` (JPEG 90) vs `target/ar2/export/P1100556.jpg` (JPEG 95) measured `R=3.247 G=2.794 B=3.460 overall=3.167/255` with zero pixel shift (`dx=0 dy=0`). For reference, saving `target/dv18/apple_srgb/P1100556.tif` downscaled to `1069x1600` as PIL JPEG 90 produces `5.201 / 255` from JPEG 90 quantization and 4:2:0 subsampling alone.
3. **`check-develop.mjs` checks 20 & 31**: Because new unassigned photographs now default to `Neutral (Apple)` rather than Rollchrome's engine, checks 20 and 31 select `neutral-rollchrome` on `DSCF0002.RAF` / `DSCF0005.RAF` before asserting Rollchrome's defaults (`25`, `50`) and `capture_sharpening: 80`. All assertions remain unchanged.
4. **`apple_s_noise_reduction_and_sharpness_reach_the_export_when_set`**: Synthetic `LinearRaw` DNGs do not engage Core Image's CFA NR/sharpness stages, so the test verifies `plan_develop` + `apple_options_for_action` scaling unconditionally and exercises full `execute_develop` output difference against `~/Desktop/Revelar/IN/P1100556.RW2` when present.

### `apple_preview_bench` Timing Medians

| File | Draft (535×800) median | Full (1069×1600) median |
| --- | --- | --- |
| `P1100528.RW2` (portrait) | **104.0 ms** (budget ≤ 150 ms) | **241.3 ms** (budget ≤ 400 ms) |
| `P1100556.RW2` | **137.6 ms** (budget ≤ 150 ms) | **336.7 ms** (budget ≤ 400 ms) |
| `P1100560.RW2` | **100.7 ms** (budget ≤ 150 ms) | **193.1 ms** (budget ≤ 400 ms) |

### Screenshots

- `frontend/rollchrome/layout-proof/develop-apple-neutral.png` — visually verified: `NOISE REDUCTION [APPLE] 50` and `CAPTURE SHARPENING [APPLE] 40` sliders on Apple's neutral.
- `frontend/rollchrome/layout-proof/develop.png` — full Develop view layout proof.

### Gate Outputs (Before → After)

- `cargo fmt --all --check`: exited 0
- `cargo clippy --workspace --all-targets -- -D warnings`: exited 0
- `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: exited 0
- `cargo build --workspace`: exited 0
- `cargo test --workspace`: `1241 → 1245 passed, 5 ignored`
- `cargo test -p rollchrome-core`: `549 → 549 passed`
- `cargo test -p rollchrome-core --features apple-raw`: `553 → 556 passed`
- `cargo test -p rollchrome-core --features film`: `574 → 574 passed, 3 ignored`
- `cargo test -p rollchrome-desktop`: `30 → 31 passed`
- `npm --prefix frontend/shared run build`: exited 0 (`tsc`)
- `npm --prefix frontend/rollchrome run typecheck`: exited 0 (`vue-tsc --build --force`)
- `npm --prefix frontend/rollchrome run build`: exited 0 (`vite build`)
- `npm --prefix frontend/rollchrome run check:transport`: exited 0 (`41 files`)
- `npm --prefix frontend/rollchrome run check:develop`: `34 → 35 checks verified successfully`
- `npm --prefix frontend/rollchrome run check:strip`: exited 0 (`72 assertions passed`)
- `npm --prefix frontend/rollchrome run check:shell`: exited 0 (`120 assertions passed`)

---

## Review

*Written by the architect.*

### Review 1 · **Changes requested** (2026-11-29)

**Checked:** the diff (`main...ar-2`, 28 files); the three test files outside `develop.rs` only add the two new
fields as `None` to struct literals. The timings meet the targets (draft 100.7–137.6 ms, full 193.1–336.7 ms).
Decoding full previews at full size and downscaling, instead of `scaleFactor`, is an accepted deviation: it is
what makes the preview match the export, and it stays inside the budget. **The preview-versus-export
difference** (3.17 / 255 against 2) is JPEG noise, as the report says: shrunk to a 400 px and a 200 px long edge,
the two measure **0.41** and **0.21 / 255**, with a signed mean of 0.04 / 255. They are the same picture.

**One change:**

1. `apple_s_noise_reduction_and_sharpness_reach_the_export_when_set` reads
   `$HOME/Desktop/Revelar/IN/P1100556.RW2` when it exists. A test must not depend on a file outside the
   repository: it passes differently on this Mac and on any other, and silently skips its strongest part. Remove
   that branch. Rename the test to what its remaining assertions show,
   `apple_s_noise_reduction_and_sharpness_reach_core_image_s_options`. Show the real-file effect instead in the
   report, by running `apple_neutral` (or a flag on `apple_preview_bench`) on P1100556 with Apple's defaults and
   with NR 60 / sharpness 80, and reporting the mean difference between the two outputs (it must not be 0).
   Report the counts after.

### Report 2

- [`crates/rollchrome-core/src/tools/develop.rs`](../../crates/rollchrome-core/src/tools/develop.rs):
  - Removed the `$HOME/Desktop/Revelar/IN/P1100556.RW2` branch from the unit test and renamed it to `apple_s_noise_reduction_and_sharpness_reach_core_image_s_options`.
- [`crates/rollchrome-core/examples/apple_neutral.rs`](../../crates/rollchrome-core/examples/apple_neutral.rs):
  - Added optional `--nr <value>` and `--sharpness <value>` flags so real-file NR/sharpness differences can be measured via the export path.
- Real-file measurement on `P1100556.RW2` (`apple_neutral` with Apple defaults vs `--nr 60 --sharpness 80`):
  - `P1100556 defaults vs NR=60/sharp=80: R=2.516 G=2.624 B=3.049 overall=2.750/255` (non-zero).
- Gate outputs after final edit:
  - `cargo fmt --all --check`: exited 0
  - `cargo clippy --workspace --all-targets -- -D warnings`: exited 0
  - `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings`: exited 0
  - `cargo test -p rollchrome-core`: `549 passed, 0 ignored`
  - `cargo test -p rollchrome-core --features apple-raw`: `556 passed, 0 ignored`
  - `cargo test --workspace`: `1245 passed, 5 ignored`

### Review 2 · **Approved** (2026-11-29)

`2e0cc1f`: the test no longer reads anything outside the repository (no `Desktop/Revelar` left in the code) and
is named for what it checks; the real-file effect is in the report (NR 60 / sharpness 80 against Apple's
defaults on P1100556: 2.75 / 255, so the sliders reach Core Image). Gates re-run: fmt and both clippy runs clean;
workspace **1245** (5 ignored), `rollchrome-core` **549**, `--features apple-raw` **556**, `--features film` **574**
(3 ignored), `rollchrome-desktop` **31**; typecheck and build clean; `check:develop` **35**, `check:strip`,
`check:shell`, `check:transport` passing. The screenshot shows both slider labels tagged "Apple".

**For later, not this step:** the filmstrip's caption still says "None" for a photograph on the default neutral,
while the picker now says "Neutral (Apple)".
