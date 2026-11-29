# Rollchrome's neutral from Apple's RAW engine

> **Written 2026-11-29** by the architect, from the owner's direction after DV-18: *"it is better, but I still
> like the raw files a bit more … for Raw I think we need to replicate the Apple engine, in Photomator I really
> get that."* The owner compares against macOS's Quick Look and Photomator. Both show a RAW developed by
> **Core Image's RAW engine**, the same one `sips` uses and DV-11 to DV-18 were fitted against.

## Why fitting has reached its limit

DV-11 to DV-18 rebuilt Apple's neutral from measurements: a tone curve, an exposure per make, a highlight
taper, one 3×3 colour matrix per camera. DV-18 brought the LX100 within 0.05 EV of Apple's brightness and to
Apple's median red. What is left cannot be fitted with those tools:

1. **Apple's camera profiles are not a matrix.** They correct hue and saturation per colour region; a matrix
   moves every hue at once, which is why DV-18's richer reds made near-greys 2–4% cooler.
2. **Apple decides per photograph.** It brightened P1100560 by almost nothing and the darker frames by about
   +0.25 EV. A fixed calibration cannot.
3. **Apple tone-maps locally** (shadows lifted and highlights held region by region), and eases out-of-gamut
   colours in where Develop clips them.

Rollchrome only runs on macOS, so it can ask Core Image to develop the RAW itself, as Photomator does. The
neutral is then Apple's by construction, not by approximation.

## What changes

- **The neutral becomes Core Image's** (`CIRAWFilter`) on macOS. Develop's Neutral, every look built on top of
  it, Edit opening a RAW, Batch and `rollchrome-cli` all get the same picture, because they all go through
  `develop_neutral_linear` / `develop_for_edit_with` today.
- **Develop's controls map onto Apple's.** Exposure → `exposure`; noise reduction → `luminanceNoiseReductionAmount`
  (and colour NR); capture sharpening → `sharpnessAmount`; lens correction → `isLensCorrectionEnabled`. The
  defaults are Apple's defaults, which is what Quick Look and Photomator show.
- **Both neutrals can be chosen** (the owner, 2026-11-29). Develop offers "Neutral (Apple)", the default, and
  "Neutral (Rollchrome)", today's. Rollchrome's is also the fallback for a RAW Core Image cannot open (a camera
  newer than the installed macOS), for builds on other systems, and for CI, which runs on Linux.

## What it costs

- **New dependencies (G8):** Rust bindings to Core Image and Core Graphics, the `objc2` family
  (`objc2`, `objc2-foundation`, `objc2-core-image`, `objc2-core-graphics` or equivalent). macOS only, behind a
  cargo feature, like `ort` is behind `segment`: `core` still builds and tests without it (G2), and the Linux CI
  never links it.
- **CI cannot test the Apple path.** Its tests run on the Mac only (`#[cfg(target_os = "macos")]`), and the gate
  list gains a macOS-only command. The fallback path stays fully tested on CI.
- **Our own noise reduction, capture sharpening, lens correction and the RW2 black-level fix (DV-9, DV-10,
  DV-14, DV-16) are not used on the Apple path.** Apple's own replace them. They remain for the fallback.
- **The film looks were fitted on top of our neutral** (DV-6, `d4ed3d7`). Our neutral was fitted to Apple's, so
  the looks should transfer, but this has to be measured, not assumed (step AR-3).
- **The neutral calibrations of DV-11 to DV-18** remain for the fallback only.

## Steps

| Step | What | Who |
|---|---|---|
| **AR-0** | **Spike.** A Rust example that develops one RW2 through `CIRAWFilter` with default options and writes a 16-bit TIFF; confirm the bindings expose `CIRAWFilter` and its options, measure it against `sips`' rendering of the same file (`measure_neutral.py`), and time it against Develop today. Not merged; it decides whether AR-1 is written as planned. | Architect |
| **AR-1** | **The Apple path in `rollchrome-core`.** `media::develop::apple`, behind feature `apple-raw` and `cfg(target_os = "macos")`: a RAW's bytes and Develop's options in, linear ProPhoto out at the stage `apply_neutral` hands on today, so everything after it is unchanged. Fallback to the existing path when Core Image refuses a file, reported as a warning. | agy (done) |
| **AR-2** | **Wire it in.** A choice of neutral in Develop, Apple's by default and Rollchrome's beside it, carried in the sidecar. Develop, the preview, Edit's RAW opening, Batch and the CLI use it on macOS. Acceptance against `sips` on the owner's 20 RW2s (and the XZ-1 and D610 files used before): mean difference ≤ 1/255 per channel, no file worse than 2/255. `check:develop` within its timing budgets. | agy (done) |
| **AR-3** | **The looks on the new neutral.** Re-measure the built-in looks and film LUTs on the Apple neutral against their DV-6 references; refit only if they moved. | agy, architect measures (done) |

## AR-0 · the spike (2026-11-29): it works, and it matches Apple exactly

[`apple-raw-spike/`](apple-raw-spike/) holds the spike: 60 lines of Rust over `objc2-core-image` 0.3.2,
`objc2-core-graphics` and `objc2-foundation` (the bindings expose all of `CIRAWFilter`: exposure, boost, local
tone map, noise reduction, sharpness, lens correction, gamut mapping, highlight recovery, and a filter slot in
linear space). It opens a RAW with `CIRAWFilter::filterWithImageURL`, takes `outputImage` with Apple's defaults,
and renders it through a `CIContext` into memory.

On the owner's 20 RW2s, against `sips`' renderings:

| | Result |
|---|---|
| Mean difference per channel | **0.02–0.05 / 255** on every file |
| 99th percentile | **1 / 255** on every file (rounding, and `sips`' P3 → sRGB step) |
| `measure_neutral.py` | clipping, brightness and red chroma equal to Apple's on all 20 (redC 1.00, EV ±0.00) |
| Time to develop one 12 MP RW2 | **about 250 ms** on the M4 Pro (GPU), against 0.67 s for Develop's neutral today (DV-8) |
| Linear output | 32-bit float, linear, extended range (values above 1.0 kept: max 1.083 on P1100560), so Develop's later stages can take it |

AR-1 goes ahead as planned.

## The owner's decisions (2026-11-29)

1. **AR-0 goes ahead.**
2. **Both neutrals are offered in Develop**, Apple's by default.
3. Quick Look and Photomator: **Photomator is the target** where they differ.

## The owner's decision on AR-3 (2026-11-29)

After the exposure-matched sheets (`target/ar3/sheets/`, AR-3 Review 2): **the looks stay on Rollchrome's
development, as they are.** "A as today is quite good already." Apple's engine is the neutral (Develop's export
and preview, Edit's RAW opening); the 12 built-in looks and the 18 film simulations keep starting from
Rollchrome's own development. `develop_apple_linear` stays in the code, used by `look_sources`, so the question can
be measured again if the looks are ever revisited. The Apple-raw plan is complete.
