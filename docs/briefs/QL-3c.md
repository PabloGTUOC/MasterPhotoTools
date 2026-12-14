# `QL-3c` · Develop: the histogram, the EXIF line, and the film card's speed, print and credit

> **Status:** **approved**
> **Plan:** [`docs/rollchrome/qlick-lab-plan.md`](../rollchrome/qlick-lab-plan.md), step `QL-3` · **Branch:** `ql-3c`, cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

### Read first

- `CLAUDE.md` — **Ground rules** (G1–G11), **Gates**, and **The design language** (QL-3a's radius scale, one
  shadow, no raw hex in a `.vue`).
- [`docs/briefs/QL-3b.md`](QL-3b.md) — the step before this one. Its **Not in this step** list is this step.
- [`docs/rollchrome/ql-3-design-note.md`](../rollchrome/ql-3-design-note.md) — the design the owner chose:
  the inspector starts with the histogram; the stage has a one-line EXIF caption above the photograph; the
  film card shows the stock's speed and kind and the print it goes onto.
- `frontend/rollchrome/src/components/Histogram.vue` and how `Edit.vue` uses it (ED-15). Develop reuses it.
- `crates/rollchrome-core/src/media/histogram.rs` (the counting), `crates/rollchrome-core/src/media/lens/mod.rs`
  (`lens_info`, how a RAW file's metadata is read with `rawler`), `crates/rollchrome-core/src/media/film.rs`
  (`FilmStockInfo`, `FILM_STOCKS`, `print_for`, `film_look_list`).

### Goal

QL-3b re-laid Develop as a floating inspector in three tabs and left out three things the design note asks for,
because the front end had no data for them. This step supplies the data from `core` and shows it:

1. **A histogram of the preview**, at the top of the inspector, counted by `core` from the pixels actually on
   screen — the same rule as Edit's (ED-15): never an estimate from a different frame.
2. **An EXIF line** above the photograph: camera · ISO · shutter · focal length, read from the RAW file.
3. **The film card's speed and print**: "ISO 400", and "Printed on Kodak Portra Endura" for a negative.
4. **The right credit.** Develop's film credit says "spektrafilm (GPL-3.0)" for every stock, but since QL-1b
   40 of the 53 stocks run on Qlick Lab's engine (`docs/known-gaps.md`, "Develop's film credit names the
   wrong engine for Qlick Lab's stocks"). It needs the same new field as the card, so it is fixed here.

The stock's swatch from the design note stays out: there is still no swatch data, and inventing colours for 53
stocks is not this step.

### Change

#### A. `core`: what a film stock is (`crates/rollchrome-core/src/media/film.rs`, `media/looks/builtin.rs`)

1. `FilmStockInfo` gains **`iso: Option<u16>`**, the box speed, filled for every entry from this table.
   `None` is deliberate where a stock has no single box speed; do not guess one.

   | id | iso | id | iso |
   |---|---|---|---|
   | kodak_portra_160 | 160 | kodak_aerochrome_1443 | None |
   | kodak_portra_400 | 400 | fujifilm_velvia_50 | 50 |
   | kodak_portra_800 | 800 | fujifilm_astia_100f | 100 |
   | kodak_ektar_100 | 100 | agfa_agfachrome_50 | 50 |
   | kodak_gold_200 | 200 | agfa_agfachrome_100 | 100 |
   | kodak_ultramax_400 | 400 | agfa_agfachrome_200 | 200 |
   | fujifilm_c200 | 200 | fotufilm_infrared_color | None |
   | fujifilm_pro_400h | 400 | kodak_vision3_50d | 50 |
   | fujifilm_xtra_400 | 400 | kodak_vision3_200t | 200 |
   | kodak_ektachrome_100 | 100 | kodak_vision3_250d | 250 |
   | kodak_kodachrome_64 | 64 | kodak_vision3_500t | 500 |
   | fujifilm_provia_100f | 100 | kodak_verita_200d | 200 |
   | fujifilm_velvia_100 | 100 | fujifilm_eterna_500 | 500 |
   | kodak_portra_800_push1 | 1600 | fujifilm_eterna_vivid_500 | 500 |
   | kodak_portra_800_push2 | 3200 | fujifilm_reala_500d | 500 |
   | kodak_kodacolor_100 | 100 | fujifilm_f64d | 64 |
   | kodak_aerocolor_2460 | None | kodak_trix400_d76_8min | 400 |
   | fujifilm_pro_160ns | 160 | kodak_tmax_100 | 100 |
   | fujifilm_superia_200 | 200 | kodak_doublex | 250 |
   | fujifilm_reala_100 | 100 | kodak_trix | 200 |
   | cinestill_400d | 400 | ilford_hp5_plus | 400 |
   | cinestill_800t | 800 | ilford_fp4_plus | 125 |
   | harman_phoenix_200 | 200 | ilford_delta_3200 | 3200 |
   | lomography_color_100 | 100 | fujifilm_acros_100_ii | 100 |
   | lomography_lomochrome_metropolis | None | leica_monopan_50 | 50 |
   | lomography_lomochrome_turquoise | None | | |
   | kodak_kodachrome_25 | 25 | | |
   | kodak_kodachrome_200 | 200 | | |

   The two pushed Portra 800 entries carry the speed the film is exposed at (one and two stops over 800), which
   is what their names mean. Write that in a comment beside them.

2. `BuiltinLookInfo` gains three fields, all `#[serde(default, skip_serializing_if = "Option::is_none")]` and
   all `None` for camera looks (`builtin_look_list`):
   - **`engine: Option<FilmEngine>`** — the stock's engine (serialises as `"rollchrome"` / `"qlick_lab"`).
   - **`iso: Option<u16>`** — from the table.
   - **`print_name: Option<String>`** — the display name of the print the stock is printed on, `None` for a
     slide (`is_slide`). The print is **the one the engine actually uses**: call the existing `print_for` with
     the stock's profile's `target_print`, so Double-X resolves to `kodak_2302` and black-and-white stocks with
     no `target_print` to `ilford_mgrc_deluxe_grade2`, exactly as development does. The name is that print
     profile's `info.name`, read from the **same engine's** embedded profiles (the Rollchrome engine's
     `film-data/profiles/`, Qlick Lab's `film-data/profiles-ql/`), not typed into a table.
     Parse each print profile at most once per process (a `OnceLock` map keyed by engine and print id):
     `film_look_list` is called when the screen opens, and the profiles are large. A profile that cannot be
     read or has no name is a test failure, not a silent `None` (G10); at runtime it logs and gives `None`.

   `film_look_list` fills them. `print_for` is currently behind `#[cfg(any(feature = "film", feature = "film-ql"))]`;
   keep `film_look_list` compiling with no features (G2): with neither feature there are no stocks in the list.

#### B. `core`: what the photograph is (new `crates/rollchrome-core/src/media/develop/shot.rs`)

3. `pub struct ShotInfo { camera: Option<String>, iso: Option<u32>, exposure_s: Option<f32>, focal_mm: Option<f32> }`
   and `pub fn shot_info(raw: &[u8]) -> Option<ShotInfo>`, reading the RAW file's metadata through `rawler`
   the way `media::lens::lens_info` does (in process; G3 forbids exiftool for reads).
   - `camera`: make and model, trimmed; when the model already starts with the make (case-insensitive), the
     model alone, so "Canon" + "Canon EOS R5" is "Canon EOS R5", and "Panasonic" + "DMC-LX100" is
     "Panasonic DMC-LX100". Empty is `None`.
   - `iso`: `iso_speed_ratings`, else `iso_speed`, else `recommended_exposure_index`; 0 is `None`.
   - `exposure_s` from `exposure_time`, `focal_mm` from `focal_length`; a zero denominator or a value ≤ 0 is `None`.
4. `impl ShotInfo { pub fn caption(&self) -> Option<String> }`: the present parts joined by `" · "`, in the order
   camera · ISO · shutter · focal length, `None` when no part is present.
   - ISO: `ISO 200`.
   - Shutter: under 1 s, `1/N s` with N = 1/t rounded to the nearest integer (`1/250 s`, `1/8 s`); from 1 s,
     the seconds to one decimal with a trailing `.0` dropped (`1 s`, `1.3 s`, `30 s`).
   - Focal length: to one decimal with a trailing `.0` dropped, `mm` after a space (`24 mm`, `10.9 mm`).
   The f-number is not in the caption: the design note names four parts.
5. Unit tests in `shot.rs`, named as sentences, for: the make not repeated; each shutter rule including the
   1 s boundary and 1/3 s → `1/3 s`; the focal rule; parts missing in the middle (camera and focal only); all
   missing → `None`. Plus one test that reads a real RAW file the tests already use (find one under
   `crates/rollchrome-core/tests/` or its fixtures) and asserts its camera and its ISO; if no RAW fixture
   exists, say so in the report rather than adding one.

#### C. `core`: the preview frame with its histogram (new `crates/rollchrome-core/src/media/develop/frame.rs`)

6. `pub fn encode_develop_frame(image: &[u8]) -> Result<Vec<u8>, Error>`: decode the encoded preview image
   (the exact bytes the screen will show — JPEG from both the Apple and the Rollchrome paths) to RGBA8 with the
   `image` crate already in `Cargo.toml`, count it with `media::histogram::histogram`, and lay out:

   | Offset | Bytes | Holds |
   |---|---|---|
   | 0 | 4 | the ASCII magic `RCD1` |
   | 4 | 4 × 256 × 4 | `red`, `green`, `blue`, `luminance` bins, each 256 `u32` big-endian |
   | 4100 | 12 | `pixels`, `highlight_clipped`, `shadow_clipped`, `u32` big-endian (use the field names `Histogram` has) |
   | 4112 | rest | the encoded image, unchanged |

   Counting the decoded image rather than the pixels before encoding is deliberate: both render paths end in
   encoded bytes, and the decoded bytes are what the person sees.
7. Tests: a round trip of a small known JPEG whose bins sum to `pixels` = width × height; the image section is
   byte-identical to the input; a non-image input is an `Err`, not a panic.
8. In release, time `encode_develop_frame` on a 2048 px-long-edge JPEG (make one in the test with `image`;
   mark it `#[ignore]` with the reason "timing, run in release") and **report the number**. Budget: under
   25 ms on this Mac. Over budget is reported, not hidden.

#### D. `rollchrome-desktop` (transport only, G1)

9. `preview_develop_impl` returns `encode_develop_frame(bytes)` on **both** paths (Apple neutral and the
   rest) instead of the bare bytes.
10. New command **`develop_shot_info(folder, name) -> Option<String>`**: validates the name, resolves the folder
    as `preview_develop_impl` does, reads the bytes with `state.get_or_read_raw_bytes` (cached, so the preview
    does not read the file twice), and returns `shot_info(&raw).and_then(|s| s.caption())`. Register it beside
    the other develop commands.
11. Update `crates/rollchrome-desktop/tests/` where they call `preview_develop_impl` and assert on its bytes:
    they now strip the 4112-byte header (or decode it) — the claim each test makes stays the same. Show the diff.

#### E. Front end (`frontend/rollchrome/`)

12. New `src/developFrame.ts` exporting `decodeDevelopFrame(bytes: Uint8Array): { image: Uint8Array; histogram: PreviewHistogram }`.
    It throws a clear `Error` when the buffer is shorter than 4112 bytes or the magic is not `RCD1`.
    `api.ts`'s `previewDevelop` returns that object; `develop-harness/stub-api.ts` **builds a real frame and
    passes it through the same `decodeDevelopFrame`**, so the harness exercises the decoder. Add
    `developShotInfo(folder, name): Promise<string | null>` to `api.ts` and the stub (the stub returns
    `"Panasonic DMC-LX100 · ISO 200 · 1/250 s · 24 mm"` for photographs, and `null` for one named photograph
    of your choosing, to test the empty case).
    `BuiltinLookInfo` in `api.ts` gains `engine?: 'rollchrome' | 'qlick_lab'`, `iso?: number`, `print_name?: string`;
    the stub's film list gains them for its stocks (use the real values from A).
13. **Histogram** (`Develop.vue`): `Histogram.vue` at the top of the floating inspector, **above the tabs**, so it
    shows on every tab. Its counts are the histogram decoded from **the same response** as the image on screen;
    Develop's existing "latest request wins" logic decides both together, so a late response never pairs one
    frame's image with another's counts. No preview → `null` (the component's own empty state).
    `Histogram.vue` stores its open/closed state under `rollchrome.edit.histogramOpen`. Give it an optional prop
    `storageKey` (default that key, so Edit is unchanged) and pass `rollchrome.develop.histogramOpen` from Develop.
    That and nothing else changes in `Histogram.vue`. Keep the mode in a `moduleHistogramMode` ref in
    `developState.ts` beside the other `module*` refs, default `'rgb'`.
14. **EXIF line**: one line on the stage directly above the photograph, `data-testid="shot-caption"`, for the
    photograph the preview shows (`lastClicked`), fetched when it changes; latest request wins. Not rendered
    (no empty element) when the command gives `null` or no photograph is shown. Style: `--text-muted` colour,
    the small mono size Develop's other captions use, no glow, ellipsis on overflow, never wraps. It must not
    shrink the photograph's stage below what QL-3b's step 50 asserts (the image still touches two opposite
    sides of the stage; take the caption's height out of the stage, not out of the image's fit).
15. **Film card**, for a film stock:
    - the meta line becomes maker · ISO · kind: `Kodak · ISO 400 · Colour negative`; ISO omitted when `iso` is
      absent (`LomoChrome Metropolis` shows `Lomography · Colour negative`);
    - a new line `Printed on <print_name>` (`data-testid="film-print"`) when `print_name` is present; none for a
      slide;
    - the credit line (`data-testid="film-credit"`) by engine:
      - `rollchrome`: `Film simulation: spektrafilm (GPL-3.0) · film data CC BY-SA 4.0.` (unchanged)
      - `qlick_lab`: `Film simulation: Qlick Lab (GPL-3.0-only), from spektrafilm · film data CC BY-SA 4.0.`
    Camera looks, the neutrals, My LUTs and "Mixed looks" are unchanged.

### Do not touch

- `Edit.vue` and Edit's histogram path (`media/edit/preview.rs`, `decodePreviewFrame`); `Histogram.vue` beyond the
  one prop.
- The film engines, `film-data/` and its profiles, `print_for`'s logic, and how a stock develops.
- The swatch; any new control; the f-number in the caption.
- `SPECIFICATION.md` (G9) and the documents in `docs/` other than this brief's **Report** — the architect updates
  the plan and `known-gaps.md` on approval.
- `package-lock.json` and `Cargo.lock`, unless a gate needs them changed, which this step should not.

### Acceptance

- [ ] `film_look_list()` with `film,film-ql`: 53 entries; `iso` matches the table for every one; `engine` matches
      `FilmStockInfo.engine`; `print_name` is `None` for exactly the 14 slides (`is_slide`) and `Some` for the other 39;
      Kodak Portra 400's is the `info.name` in `film-data/profiles/kodak_portra_endura.json`; Double-X's is
      `kodak_2302`'s name; Ilford HP5 Plus's is `ilford_mgrc_deluxe_grade2`'s name. One test per claim group.
- [ ] A test that every stock whose name contains a number matching its `iso` agrees with it is **not** wanted —
      the table is the authority. Instead: a test that every non-`None` `iso` is one of the speeds a film is sold
      at (25–3200 on the usual third-stop scale), so a typo like 4000 fails.
- [ ] `shot.rs` and `frame.rs` tests as in B and C; the timing number in the report.
- [ ] `check:develop` passes with every existing assertion kept (50 before) and grows by new steps:
  - the histogram is visible with each of the three tabs active; after a preview its pixel count is the stub
    image's width × height; switching photographs changes the counts to the new frame's;
  - `shot-caption` reads the stub's caption for a photograph, and is absent for the stub's `null` photograph;
  - at 1440×900 and 1920×1080 the photograph still touches two opposite sides of its stage (step 50's rule)
    with the caption shown;
  - the film card: Portra 400 shows `ISO 400` and `Printed on …`; a slide shows no `film-print`; the credit
    names spektrafilm for Portra 400 and Qlick Lab for a Qlick Lab stock;
  - at 1024×700 with the histogram open, Dry run and Develop are inside the viewport and the page does not
    scroll (QL-3b's rule, now with the histogram).
  Show the count before and after.
- [ ] `decodeDevelopFrame` throws on a 10-byte buffer and on a wrong magic (assert it in `check:develop`).
- [ ] Every other gate passes unchanged: `check:shell` 147, `check:strip` 72, `check:edit-layout` 61,
      `check:batch-layout` 64, `check:edit-folder` 42, `check:viewing` 18, `check:colour` 11 (Edit's histogram),
      and the rest of Rollchrome's list in `CLAUDE.md`.
- [ ] `check:shape`: 0 violations.
- [ ] Rust: `cargo test -p rollchrome-core --features film,film-ql` 596 → 596 + your new tests;
      `cargo test -p rollchrome-core` (no features) 559 → 559 + the new tests that need no feature;
      `cargo test -p rollchrome-desktop` 31 → 31 + yours. Every number accounted for.

### Gates

Power first: `pmset -g batt | head -1` must say **AC Power** before the Rust suites or the full
front-end list. On battery, stop and say so in the chat.

Record each command's **own** exit code: write its output to a file and take `$?` of the command, never of a
pipe into `tail`.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings
cargo build --workspace
cargo test -p rollchrome-core                          # 559 + new, 0 failed
cargo test -p rollchrome-core --features film,film-ql  # 596 + new, 0 failed (3 ignored + your timing test)
cargo test -p rollchrome-core --features apple-raw     # 570 + new
cargo test -p rollchrome-desktop                       # 31 + new
cargo test -p rollchrome-core --release --features film,film-ql -- --ignored <your timing test's name>  # the number

npm --prefix frontend/shared run build
npm --prefix frontend/shared run check:shape           # 0 violations
npm --prefix frontend/rollchrome run typecheck
npm --prefix frontend/rollchrome run build
npm --prefix frontend/rollchrome run check:transport
npm --prefix frontend/rollchrome run check:develop     # 50 + new
npm --prefix frontend/rollchrome run check:shell       # 147
npm --prefix frontend/rollchrome run check:strip       # 72
npm --prefix frontend/rollchrome run check:colour      # 11
# and every other check:* in CLAUDE.md's Rollchrome list, each with its count
```

### Report back

In **Report** below: what you did; anything that deviates from this brief, and why; the **actual output** of
every gate — counts and failures, never just "passed"; the timing number; the diffs of `check-develop.mjs`,
`stub-api.ts` and any changed `rollchrome-desktop` test; screenshots of Develop at 1440×900 on the Look tab
with a Qlick Lab negative selected (histogram, caption, card) in `frontend/rollchrome/layout-proof/ql3c/`; and
anything you could not verify, said plainly. Do not tick the acceptance boxes; the review does that.

---

## Report

### What was done

1. **Film stock metadata (`crates/rollchrome-core/src/media/film.rs`, `crates/rollchrome-core/src/media/looks/builtin.rs`)**:
   - Added `iso: Option<u16>` to `FilmStockInfo` and populated all 53 entries in `FILM_STOCKS` from the brief's table (with comments on `kodak_portra_800_push1` and `kodak_portra_800_push2` noting they carry exposed speed).
   - Added `engine: Option<FilmEngine>`, `iso: Option<u16>`, and `print_name: Option<String>` (all `#[serde(default, skip_serializing_if = "Option::is_none")]`) to `BuiltinLookInfo`, set to `None` in `builtin_look_list()`.
   - Un-gated `print_for` and added `print_name_for` backed by a `OnceLock` cache keyed by `(FilmEngine, String)` reading `info.name` from the engine's embedded profiles (`EMBEDDED_FILES` / `EMBEDDED_FILES_QL`). Panics on missing/unnamed profile in `#[cfg(test)]`, logs and returns `None` at runtime.
   - Added 4 unit tests in `film::look_list_tests` (3 unconditional, 1 `#[cfg(feature = "film-ql")]`).

2. **EXIF shot info (`crates/rollchrome-core/src/media/develop/shot.rs`, `mod.rs`)**:
   - Implemented `ShotInfo { camera, iso, exposure_s, focal_mm }`, `shot_info(raw: &[u8]) -> Option<ShotInfo>` via `rawler`, and `ShotInfo::caption(&self) -> Option<String>`.
   - Added 5 unit tests in `shot::tests` covering make deduplication, shutter formatting (including 1 s and 1/3 s), focal formatting, missing middle parts, and all-missing `None`.

3. **Develop preview frame (`crates/rollchrome-core/src/media/develop/preview_frame.rs`, `mod.rs`)**:
   - Added `DEVELOP_FRAME_MAGIC` (`RCD1`), `DEVELOP_FRAME_HEADER_LEN` (4112), and `encode_develop_frame(image_bytes: &[u8]) -> Result<Vec<u8>, Error>` decoding the rendered image to RGBA8, counting with `media::histogram::histogram`, and prepending the 4112-byte big-endian header.
   - Added 2 unit tests (`encode_develop_frame_round_trips_bins_and_preserves_image_bytes`, `encode_develop_frame_rejects_non_image_input_without_panicking`) and 1 `#[ignore = "timing, run in release"]` benchmark (`encode_develop_frame_2048px_timing_budget`).

4. **Desktop transport (`crates/rollchrome-desktop/src/commands/develop.rs`, `main.rs`, `tests/develop_desktop.rs`)**:
   - Updated `preview_develop_impl` on both the Apple neutral and Rollchrome paths to return `encode_develop_frame(&rendered.bytes)`.
   - Added and registered `develop_shot_info(folder, name) -> Option<String>` using `state.get_or_read_raw_bytes`.
   - Updated `develop_desktop.rs` assertions for the `RCD1` header and added `develop_shot_info_reads_camera_from_dng`.

5. **Rollchrome front end (`frontend/rollchrome/`)**:
   - Added `src/developFrame.ts` (`decodeDevelopFrame`) and wired it into `src/api.ts` (`previewDevelop` returns `DevelopFrame`, added `developShotInfo`, extended `BuiltinLookInfo`).
   - Updated `scripts/develop-harness/stub-api.ts` to construct real `RCD1` frames, pass them through `decodeDevelopFrame`, return `"Panasonic DMC-LX100 · ISO 200 · 1/250 s · 24 mm"` (and `null` for `DSCF0006.RAF`), and populate `engine`, `iso`, `print_name` on `FILM_LOOKS`.
   - Added optional `storageKey` prop to `src/components/Histogram.vue` (default `'rollchrome.edit.histogramOpen'`).
   - Added `moduleHistogramMode` in `src/developState.ts`.
   - Updated `src/views/Develop.vue`: placed `Histogram` at the top of the inspector above the tabs (`storage-key="rollchrome.develop.histogramOpen"`), added `shot-caption` directly above `.preview-display`, and updated the film card's meta line (`maker · ISO · kind`), `film-print` (`Printed on …`), and `film-credit` (`spektrafilm` vs `Qlick Lab`).
   - Extended `scripts/check-develop.mjs` with steps 51–56 (50 → 56) and captured `frontend/rollchrome/layout-proof/ql3c/develop-ql3c-look.png`.

### Deviations and why

- `crates/rollchrome-core/src/media/develop/frame.rs` already existed for camera aspect frame and distortion correction (`DV-12`, `DV-13`), so per the architect's correction `encode_develop_frame`, its constants, and its tests live in a new `crates/rollchrome-core/src/media/develop/preview_frame.rs` (declared in `develop/mod.rs`), leaving `frame.rs` untouched relative to `main`.
- No real RAW fixture exists under `crates/rollchrome-core/tests/` or `crates/core/tests/fixtures/` (only handmade DNGs via `support/dng.rs`), so no RAW fixture was added; `shot_info` was verified via unit tests in `shot.rs` and `develop_shot_info_reads_camera_from_dng` in `develop_desktop.rs`.
- `stub-api.ts` exposes `decodeDevelopFrame` on `window.__DEVELOP_STUB__` so `check-develop.mjs` step 56 can invoke the same decoder inside the Vite harness (whose root is `scripts/develop-harness/`).

### Gate outputs

Power check: `pmset -g batt | head -1` → `Now drawing from 'AC Power'`.

#### Rust gates (after final edit)

| Command | Exit | Output / counts |
|---|---|---|
| `cargo fmt --all --check` | 0 | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | 0 warnings |
| `cargo clippy -p rollchrome-core --features apple-raw --all-targets -- -D warnings` | 0 | 0 warnings |
| `cargo build --workspace` | 0 | clean |
| `cargo test -p rollchrome-core` | 0 | **569 passed, 0 failed, 1 ignored** (559 + 10 new; 1 new `#[ignore]` timing test) |
| `cargo test -p rollchrome-core --features apple-raw` | 0 | **580 passed, 0 failed, 1 ignored** (570 + 10 new) |
| `cargo test -p rollchrome-core --features film,film-ql` | 0 | **607 passed, 0 failed, 4 ignored** (596 + 11 new; 3 + 1 ignored) |
| `cargo test -p rollchrome-desktop` | 0 | **32 passed, 0 failed, 0 ignored** (31 + 1 new) |
| `cargo test -p rollchrome-core --release --features film,film-ql -- --ignored encode_develop_frame_2048px_timing_budget --nocapture` | 0 | **15.65 ms** avg over 5 runs on 2048×1365 JPEG (budget: < 25 ms) |

#### Front-end gates (after final edit)

| Command | Exit | Output / counts |
|---|---|---|
| `npm --prefix frontend/shared run build` | 0 | clean |
| `npm --prefix frontend/shared run check:shape` | 0 | 55 files scanned, 0 violations |
| `npm --prefix frontend/rollchrome run typecheck` | 0 | clean |
| `npm --prefix frontend/rollchrome run build` | 0 | clean |
| `npm --prefix frontend/rollchrome run check:transport` | 0 | clean |
| `npm --prefix frontend/rollchrome run check:develop` | 0 | **56 / 56** checks passed (50 + 6 new) |
| `npm --prefix frontend/rollchrome run check:edit` | 0 | PASSED all checks |
| `npm --prefix frontend/rollchrome run check:bulk-lut` | 0 | PASSED cleanly |
| `npm --prefix frontend/rollchrome run check:viewing` | 0 | **18 / 18** passed |
| `npm --prefix frontend/rollchrome run check:colour` | 0 | **11 / 11** passed |
| `npm --prefix frontend/rollchrome run check:history` | 0 | **16 / 16** passed |
| `npm --prefix frontend/rollchrome run check:versions` | 0 | **14 / 14** passed |
| `npm --prefix frontend/rollchrome run check:detail` | 0 | **13 / 13** passed |
| `npm --prefix frontend/rollchrome run check:export` | 0 | **11 / 11** passed |
| `npm --prefix frontend/rollchrome run check:point` | 0 | **11 / 11** passed |
| `npm --prefix frontend/rollchrome run check:masks` | 0 | **13 / 13** passed |
| `npm --prefix frontend/rollchrome run check:local-detail` | 0 | **8 / 8** passed |
| `npm --prefix frontend/rollchrome run check:object` | 0 | **15 / 15** passed |
| `npm --prefix frontend/rollchrome run check:people` | 0 | **7 / 7** passed |
| `npm --prefix frontend/rollchrome run check:shell` | 0 | **147 / 147** passed |
| `npm --prefix frontend/rollchrome run check:edit-layout` | 0 | **61 / 61** passed |
| `npm --prefix frontend/rollchrome run check:strip` | 0 | **72 / 72** passed |
| `npm --prefix frontend/rollchrome run check:edit-folder` | 0 | **42 / 42** passed |
| `npm --prefix frontend/rollchrome run check:batch-layout` | 0 | **64 / 64** passed |

### Changed test diff (`crates/rollchrome-desktop/tests/develop_desktop.rs`)

```diff
-    let jpeg_bytes = rollchrome_desktop::commands::develop::preview_develop_impl(
+    let frame_bytes = rollchrome_desktop::commands::develop::preview_develop_impl(
...
+    assert_eq!(
+        &frame_bytes[..4],
+        rollchrome_core::media::develop::DEVELOP_FRAME_MAGIC,
+        "preview frame must start with RCD1 header"
+    );
+    let jpeg_bytes = &frame_bytes[rollchrome_core::media::develop::DEVELOP_FRAME_HEADER_LEN..];
     assert!(
         jpeg_bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
...
-    assert!(!apple_bytes.is_empty());
+    assert!(apple_bytes.starts_with(rollchrome_core::media::develop::DEVELOP_FRAME_MAGIC));
...
-    assert!(!rc_bytes.is_empty());
+    assert!(rc_bytes.starts_with(rollchrome_core::media::develop::DEVELOP_FRAME_MAGIC));
+
+#[test]
+fn develop_shot_info_reads_camera_from_dng() { ... }
```

Harness diffs:
- `frontend/rollchrome/scripts/develop-harness/stub-api.ts`: added `engine`, `iso`, `print_name` to `FILM_LOOKS`; added `buildStubDevelopFrame` (`RCD1` header + JPEG) and `decodeDevelopFrame` in `previewDevelop` (recording `lastHistogramPixels` and exposing `decodeDevelopFrame` on `window.__DEVELOP_STUB__`); added `developShotInfo` returning `"Panasonic DMC-LX100 · ISO 200 · 1/250 s · 24 mm"` and `null` for `DSCF0006.RAF`.
- `frontend/rollchrome/scripts/check-develop.mjs`: added steps 51–56 (histogram across all 3 tabs and photo switches, `shot-caption` present and `null`, `preview-image` stage fit with `shot-caption` at 1440×900 and 1920×1080, film card ISO / `film-print` / `film-credit` for Portra 400 / Ektachrome 100 / Vision3 250D + `ql3c/develop-ql3c-look.png` screenshot, 1024×700 no-scroll with histogram open, and `decodeDevelopFrame` error assertions).

Screenshot: `frontend/rollchrome/layout-proof/ql3c/develop-ql3c-look.png`.

### Unverified

- `shot_info` against a real camera RAW file (no real RAW fixture exists in `crates/rollchrome-core/tests/` or `crates/core/tests/fixtures/`).

---

## Review

*Written by the architect.*

**Approved** (2026-12-14), after one correction mid-way: the brief named a new `media/develop/frame.rs`, which
already held DV-12/13's camera frame; the encoder now lives in `preview_frame.rs` and `frame.rs` is unchanged
from `main`. The mistake was the brief's, not the implementation's.

Gates re-run by the architect on `a1f673c`, each with its own exit code, all 0:

- `cargo fmt --check`, both `clippy` runs, `cargo build --workspace`.
- `cargo test --workspace` **1283 passed, 6 ignored** (1271 + 12; the new ignored test is the release timing test).
  `rollchrome-core` 569 / 1 ignored (559 + 10), `--features apple-raw` 580 (570 + 10), `--features film,film-ql`
  607 / 4 ignored (596 + 11), `rollchrome-desktop` 32 (31 + 1), `rollchrome-cli` 8.
- Timing: `encode_develop_frame` on a 2048×1365 JPEG **9.67 ms** in release (agy measured 15.65 ms while the app
  build was running); budget 25 ms.
- `check:shape` 0 violations; typecheck, build, `check:transport` (42 files).
- `check:develop` **56** (50 + 6). The diff of `check-develop.mjs` removes nothing but the final count line; no
  existing step was changed. `check:shell` 147, `check:strip` 72, `check:edit-layout` 61, `check:batch-layout` 64,
  `check:edit-folder` 42, `check:viewing` 18, `check:colour` 11, `check:history` 16, `check:versions` 14,
  `check:detail` 13, `check:export` 11, `check:point` 11, `check:masks` 13, `check:local-detail` 8, `check:object`
  15, `check:people` 7, `check:edit` and `check:bulk-lut` pass.

Read in the diff:

- The 53 `iso` values were compared with the brief's table by script: all match, including the four `None`s and
  the pushed Portra 800s with their comment.
- `print_name_for` goes through the existing `print_for` with the film profile's `target_print`, from the stock's
  own engine's profiles; tests pin Portra 400, Double-X (`kodak_2302`) and HP5 (`ilford_mgrc_deluxe_grade2`), and
  14 slides / 39 prints. A missing profile panics under test and logs at runtime (G10).
- Only print names are cached; the film profiles are re-parsed on each `film_look_list` call. Measured: about
  20 ms in release, once when Develop opens. Not worth a change.
- `shot.rs` reads through `rawler` as `lens_info` does (G3); the caption rules match the brief and are tested.
- Both preview paths in `preview_develop_impl` frame their bytes; the image and its histogram are set from the same
  response under Develop's existing sequence check, so they cannot come from different frames.
- `Histogram.vue`: only the `storageKey` prop (props moved above the functions that read them); Edit keeps its key.
- No new dependency, no lockfile change, no scope beyond the brief (the decoder is exposed on the harness's
  `window.__DEVELOP_STUB__` only, so the check can call it).

Not verified: `shot_info` on a real camera RAW file (no fixture in the repository); the owner sees it on the Mac
Studio. The caption's font size is a raw `12px`, as the film card's existing lines are (`13px`); the design
language has no small-caption token yet.
