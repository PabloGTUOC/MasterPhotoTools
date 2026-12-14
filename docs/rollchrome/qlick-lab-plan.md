# Taking from Qlick Lab

> **Written 2026-12-01** by the architect, at the owner's request: *"check this repo
> https://github.com/Kede0111/qlick-lab, I really like the way it produces the developments and the general UI …
> I like the Blade Runner style but I want to mix with this 'rounded' one … also the functions to correct on the
> spot temp, exposure, etc."* After QL-0: *"our sims are good enough, but I like the V3 more from Qlick Lab, so take
> those V3 and cinematic from it, and add the rest."*

## What Qlick Lab is

A macOS film lab (Swift/SwiftUI app over a Rust engine), GPL-3.0, by Quentin Descotte. It is a modified version of
**Negs** (Noah Haasis, GPL-3.0-only), built on **spektrafilm-rs** (turbasvin, GPL-3.0) and **spektrafilm** (Andrea
Volpato): the same film simulation Rollchrome's DV-4 uses. Its film and paper profiles are CC BY-SA 4.0.

- **63 film and paper profiles** against Rollchrome's 21 (18 stocks and 3 papers), in spektrafilm's newer data
  format (0.3.4, density model `norm_cdfs`, `alphas`, `development_time`). Rollchrome's are 0.3.2.
- **Its own engine copy** (`crates/spektrafilm-*`), changed through Negs: it reads the 0.3.4 profiles, adds a "prep"
  stage and camera brightness matching (yosoyelchris, GPL-3.0-only). **Upstream spektrafilm-rs, at its newest commit
  (`9dd59b0`, 2026-06-15, the one Rollchrome pins), cannot read 0.3.4 profiles.**
- **Live development controls**: white balance (temperature, tint), exposure, contrast, highlights, shadows.
- **A native UI** (Liquid Glass panels, a film card, rounded surfaces). Its code cannot be reused in Rollchrome's Vue
  front end; its ideas can.

## QL-0 · the spike (2026-12-01)

The owner's four stocks (Ektar 100, Portra 160, Vision3 250D, Ektachrome 100) on four of their LX100 RW2s, Rollchrome's
film path against Qlick Lab's `spektrafilm` CLI (grain off, Qlick's default halation, 1920 px). The CLI does not apply
the app's own camera brightness matching or default recipe.

| Stock | Qlick Lab against Rollchrome |
|---|---|
| Ektachrome 100 | Up to −0.33 EV on a bright frame, saturation 0.89–1.06×, warmer indoors |
| Ektar 100 | +3–8% saturation, −0.36 EV on a bright frame |
| Portra 160 | Nearly identical, −0.37 EV on a bright frame |
| Vision3 250D | **+6–13% saturation**, cooler shadows |

Qlick Lab's frames are slightly wider: it does not recognise the LX100's lens and skips the distortion correction.

## The owner's decisions (2026-12-01)

1. **Rollchrome's simulations stay** for the stocks it has, except the motion-picture ones.
2. **Vision3 and the "cinematic" stocks come from Qlick Lab**: Vision3 50D, 200T, 250D and 500T, Verita 200D,
   Eterna 500, Eterna Vivid 500, Reala 500D, F-64D, CineStill 400D and 800T, and the cinema print films 2383, 2393
   and 2302.
3. **Every other Qlick Lab stock and paper Rollchrome lacks is added**, from Qlick Lab.

## Consequences

- **Two engines, or one.** Taking the newer profiles means Qlick Lab's engine. Whether Rollchrome's kept stocks can run
  on it unchanged (their 0.3.2 profiles through Qlick's engine, giving the same picture as today) is measured first
  (QL-1a). If they do, Rollchrome runs one engine, Qlick's; if not, two side by side, each stock on its own.
- **Licence.** Qlick Lab's engine code is GPL-3.0-only (through Negs). Rollchrome is GPL-3.0-or-later; combining is
  allowed, and Rollchrome as distributed becomes GPL-3.0-only. Credits go into `film-data/CREDITS.md` and the app's
  about box, as Qlick Lab does.
- **Edit's film LUTs (DV-6)** are made from the film path. New stocks get their LUTs by the same tool; Edit itself stays
  frozen (rescope plan).

## Steps

| Step | What | Who |
|---|---|---|
| **QL-1a** | **Measure.** Qlick Lab's engine as a dependency (pinned to a commit), behind a feature. Render Rollchrome's 14 kept stocks through it with their current profiles and through today's engine, on the owner's 20 RW2s at 1920 px; report the difference per stock. Decides one engine or two. | agy, architect reviews |
| **QL-1b** | **The stocks.** Vision3 and the cinematic stocks from Qlick Lab, the missing stocks and papers added, the kept ones unchanged; Develop's film picker grouped as Qlick Lab groups them (negative, slide, motion picture, black and white); the paper selectable for printed stocks. **Done 2026-12-02** ([brief](../briefs/QL-1b.md)): 53 stocks (13 on Rollchrome's engine, 40 on Qlick Lab's), each with a LUT built on its own engine (`(qlick lab v1)` names). Left over: choosing the paper (each stock prints on its own print), and five 0.3.2 profiles used only by a test. | agy |
| **QL-1c** | **Tungsten film in daylight.** The owner (2026-12-02): tungsten stocks (Vision3 200T, 500T, CineStill 800T) are blue in daylight by default, as the film is; a per-photograph *85B filter (daylight)* switch gives the neutral rendering Qlick Lab's engine produces. ([brief](../briefs/QL-1c.md)) | agy |
| **QL-2** | **Live corrections in Develop**: temperature, tint, contrast, highlights, shadows. On Apple's neutral through `CIRAWFilter`'s own controls; on a film look, on the scene-linear input before the film. **Done 2026-12-02** ([brief](../briefs/QL-2.md)): `corrections.rs` (ProPhoto D50 Bradford WB from Qlick Lab; highlights, shadows and contrast adapted from its `prep`, placed at our median), `CIRAWFilter` + `CIHighlightShadowAdjust` for Apple neutral, `DevelopPreview` live preview, and the Light group in Develop. | agy |
| **QL-3** | **The look**: "Blade Runner, rounded". A design note and a mockup for the owner first; then the design-language change (corner radius, translucent panels) and the screens. Design note written 2026-12-02 ([`ql-3-design-note.md`](ql-3-design-note.md)); the owner took it for both applications, always rounded, one shadow, Develop in tabs (2026-12-02). QL-3a: tokens and shared components ([brief](../briefs/QL-3a.md)), **done 2026-12-13**: the radius scale, glass and `--lift`, `SegmentedControl` as Rollchrome's screen switch in a top bar, `check:shape`; it also fixed Develop's height, so `check:strip` passes again (72). QL-3b: Develop re-laid as a floating inspector in three tabs ([brief](../briefs/QL-3b.md)), **done 2026-12-14**: Look · Light · Output, sections with a changed dot, the film card, actions always visible, crop marks on the photograph; the histogram, the EXIF line and the film card's ISO and print are left out, needing data the front end does not have. QL-3c: those three from `core` ([brief](../briefs/QL-3c.md)), **done 2026-12-14**: a histogram counted from the preview's own pixels above the tabs, the camera · ISO · shutter · focal length line above the photograph, each stock's box speed and the print its engine uses on the film card, and the credit naming the right engine. The swatch stays out: there is no swatch data. | architect, then agy |
