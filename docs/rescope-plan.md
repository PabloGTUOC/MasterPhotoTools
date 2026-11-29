# Rescope — PhotoTools manages, Rollchrome develops

> **Planned 2026-11-13. DV-7, DV-8, RS-3, DV-6 (2026-11-13), RS-1, RS-2, RS-4, DV-9, DV-10, DV-11 and DV-12 (2026-11-14) done; DV-13 (2026-11-15) done; DV-14 (2026-11-18) done; DV-15, DV-16 and DV-17 (2026-11-23) done; DV-18 (2026-11-29) done; the interface review's UI steps follow ([ui-review](rollchrome/ui-review.md)). Every step of the rescope is built; what remains is the owner's manual checks.** Steps have stable ids, `RS-1` onwards for PhotoTools and
> `DV-6` onwards for Develop, like the other plans.

## Why

Mature open-source RAW editors now exist that already have what this project would take months to
build: a library with culling, lens correction, healing, masks, Lightroom catalog import. The
owner read one (greycard, GPL-3.0, Rust) and decided on 2026-11-13: *"there are right now many open
source options for editing so it makes no sense to go so deep into that direction."*

The project keeps what no editor does for this owner: **managing photographs** (names, dates,
locations, borders, formats, the NAS library) and **developing many RAW files at once, with or
without a physical film simulation**. Spektrafilm's film stocks are what the other editors lack.

## Decisions (owner, 2026-11-13)

| | Decision | What follows |
|---|---|---|
| 1 | **The library stays.** | The NAS archive, the ledger, Ingest on the Mac, and the folder tools are untouched except where listed below. |
| 2 | **The website runs on the NAS, as today.** It stores the geopositions (tracks, OwnTracks, timeline), attaches them to photographs, and keeps the file tools: Dates, Rename, Split, Border, TIFF, Sheet, Transform, Geotag. | No new hosting. Editing is not on the website. |
| 3 | **Google Photos publishing is deleted.** | RS-1. Specification F15 no longer describes the system. G9 forbids editing the specification, so this is recorded in `known-gaps.md` instead. |
| 4 | **PhotoTools' RAW tab is removed.** RAW development lives in Rollchrome's Develop only. | RS-2. The core RAW decoding that Develop and Ingest use stays. |
| 5 | **Rename takes a name, or the folder's name.** Folder mode gives `<Folder>_001.jpg`: the folder name **replaces the whole name**, followed only by a number. | RS-3 |
| 6 | **The desktop app runs every website tool locally.** | The shared tool routes already do this. After RS-1 removes Publish, the web-only Publish screen is gone, and the two applications differ only by Ingest (Mac-only: the card reader) and the server's phone endpoint. RS-4 checks it, with no new code expected. |
| 7 | **Rollchrome's Edit and Batch Grade tabs stay as they are, and are not developed further.** | No new ED or RP steps. Their gates still run, so nothing regresses. Their pending manual checks are optional. |
| 8 | **Develop improves, in this order of value: output choices, speed, image quality.** "Many folders at once" was not chosen. | DV-7 to DV-10 |

## Steps

### PhotoTools

#### `RS-1` · Remove Google Photos publishing
**Delete:**
- the web `Publish` screen and its route;
- the server's `/api/publish/folder/*`, `/api/connectors/google/*` and `/api/ingest/sessions/*`
  routes;
- `core::publish` (`api`, `auth`, `crypto`, `publisher`, `folder`);
- the desktop `fill_publishing` and `hand_off_card` / `stage_card` commands;
- `ingest::handoff`, `ingest::staging` and `ingest::remediation` (WF-5's withdrawal: what they
  handed over to no longer exists);
- the Google environment variables and their documentation;
- any dependency that only publishing used (G8: name each in the report).

**Keep:**
- Ingest's scan, validate and deliver (card → folder, verified by hash; G5);
- Takeout import (`f2_takeout`): it reads local files and never talks to Google.
- **The location path, untouched** (owner, 2026-11-13: the phone engine "is to remain only there, not
  in the desktop app", and the desktop calls the website to get locations and apply them locally):
  - the server's `/api/timeline/owntracks` receiver, and the `/api/timeline/tracks`,
    `/api/timeline/deletions` and inventory routes that sync uses;
  - the desktop's `sync_timeline` command;
  - the desktop's connection to the website (server settings, `session_client`).
  The card hand-off being removed shares that connection, so the connection must not be deleted with
  it.
  - **Acceptance:** MV-18 (timeline sync) still applies, and the sync tests pass with unchanged
    counts.
  - The desktop app gains no phone receiver.

**Ledger:** leave old ledger tables in place with no migration that drops them. A database on the
NAS may still hold rows, and a published-photo record must not disappear. The code simply stops
reading and writing them.

**Docs:** `deployment.md`, `publish-folder-plan.md` and `workflow-plan.md` (status: withdrawn),
`known-gaps.md` (F15), and `manual-verification.md` (MV-16 and the publish checks become
withdrawn, with the date and the reason).

**Acceptance:**
- No route, command, view or test mentions Google publishing.
- Every gate passes.
- Each removed test is listed in the report by name, with why it went. G7 still applies: a removed
  test must belong to removed code, never to code that remains.

**Implementer:** agy. Large, but mechanical.

#### `RS-2` · Remove the RAW tab from PhotoTools
**Delete:**
- `RawToJpeg.vue` and its shared route;
- the server's and desktop's RAW-conversion endpoint and command (`derive_raw`, `/api/ingest/derive`);
- their tests.

**Keep:** the core decoding and derivation functions that Rollchrome or Ingest call. The brief
lists them from a `grep`, so nothing Rollchrome needs is deleted (G2: `rollchrome-core` must
still build).

**Implementer:** agy, or the local model as one narrow job.

#### `RS-3` · Rename from the folder's name
`BatchRenameParams` gains a name source:
- **blocks**: today's date / subject / camera / film, unchanged and the default, so existing
  scripts and saved settings behave the same;
- **folder**: the photograph's parent folder name, sanitised with `sanitise_block`, then
  `_001`, `_002` … in the existing order (capture time or numeric).

The Rename screen gets the choice and shows the folder-mode name in its preview.

**Rules:**
- **Photographs from several folders:** each takes its own folder's name, and numbering restarts
  per folder.
- **A folder name that sanitises to nothing** (for example `!!!`): the photograph is skipped with
  that reason, never named `_001`.
- **Sidecars** (`.photoedit`) follow, as today.
- The zero-padding width covers the folder's count, the same rule as today.

**Tests:** a folder `Playground` with three files → `Playground_001…003`; two folders in one run;
an empty sanitised name; sidecar moved; blocks mode byte-identical to before.

**Implementer:** the local model (small and exact) or agy.

#### `RS-4` · Desktop parity check
No code expected. Claude checks that every website screen left after RS-1 and RS-2 is in the
desktop navigation and runs over Tauri, and records the result here. Anything missing becomes a
step of its own.

**Done 2026-11-14, no code needed.**
- **Same tabs.** Both applications build their tool tabs from the one `sharedToolRoutes` list: Dates,
  Rename, Timeline, Geotag, TIFF, Split, Border, Sheet, Transform.
- **All run locally.** A shared view may call only `ApiClient` methods. The desktop's client implements
  that interface, and the desktop build typechecks, so every tab runs over Tauri.
- **What differs:**
  - Each application's start screen: the website's Dashboard, an index of the same tabs; the desktop's
    Ingest, since the card reader is on the Mac.
  - The desktop's Timeline is the shared one plus sync, which pulls the phone's positions from the
    server.
  - The phone's receiver stays on the server only, as the owner asked.

### Rollchrome — Develop

#### `DV-7` · Output choices, and developing without a look
**The defect found while planning:** "None (neutral)" sends no look, and the planner skips such a
photograph as *"no look chosen"*. **Today there is no way to develop a RAW file without a film look.**

Separate the two meanings:
- **Neutral**: develop with no look applied.
- **Leave alone**: not in this run.

**Output settings for the whole run:**
- **Output folder:** default `Developed` beside the RAW files, or one chosen folder. The decision
  that an existing file is skipped, never overwritten, still holds.
- **JPEG quality:** 1–100, default today's value.
- **Long edge:** original, or a number of pixels (resampled after the look, so grain is rendered
  at full size).
- **Format:** JPEG, TIFF, or **both in one pass**, developed once and encoded twice.

CLI and MCP get the same options. The defaults reproduce today's output byte for byte.

#### `DV-8` · Speed: several photographs at once
Today the run develops one photograph at a time, with parallel work only inside each one.

**Change:** develop *N* photographs concurrently. *N* is chosen from memory, not only from cores:
a 40 MP film render at f64 holds several GB, so *N* = min(cores ÷ 2, available memory ÷ measured
peak per photograph), at least 1.

**Shared resources:**
- **The GPU film path:** one device, shared, with no new contention bugs.
- **ExifWriter:** one persistent driver (G4), with writes serialised through it.

**Keep:** progress order and cancellation, plus a time per photograph and an estimate of time
remaining on the screen.

**Measure first, then set the target in the brief:**
- photographs per minute on the owner's six XZ-1 files and on a 26 MP and a 40 MP synthetic;
- one at a time against *N*;
- peak memory (the 40 MP export memory is unmeasured today).

#### `DV-6` · Save a film stock as a LUT
Already briefed ([DV-6](briefs/DV-6.md)) and still wanted. It is small and stands alone, so it
fits between the larger steps whenever an implementer is free.

#### `DV-9` · Lens correction
**Each camera behaves differently:**
- **X100VI:** fixed lens.
- **XZ-1:** fixed zoom lens. The RAF and ORF files carry the maker's correction data.
- **D60:** interchangeable lenses, with no correction data in the NEF, which needs a lens database
  (lensfun).

**First, a design note from Claude, not code:**
- what each camera's file carries;
- how greycard's `greycard-lens` does it (GPL-3.0, Rust, so code can be ported with attribution
  in each file);
- where in the pipeline it runs (on linear data, before the look).

Then a brief: distortion, vignetting and lateral chromatic aberration, each of which can be turned
off.

**Acceptance:** a straight line in a test frame stays straight to within a stated number of
pixels, and the corrections are measured on the owner's files.

#### `DV-10` · Capture sharpening
Deconvolution sharpening on the linear image (RawTherapee's capture sharpening, as greycard ports
it). It runs after noise reduction and before the look, so grain stays unsharpened, as on film.
A strength setting, with automatic radius.

**Acceptance:** edge sharpness measured on a test chart, with no halo beyond a stated overshoot,
and a speed budget per photograph.

#### `DV-11` · A camera-standard tone curve for "None (neutral)"
Added 2026-11-14 after the owner's first test: a neutral JPEG came out muted and flat beside the camera's
own rendering. Neutral used the flat base curve the built-in looks were fitted on. It gets a tone curve
measured from the camera JPEGs embedded in the owner's XZ-1 ORFs, applied per channel; the looks keep
their base. [Brief](briefs/DV-11.md).

**Acceptance:** contrast, blacks, whites and saturation within a few percent of the camera's JPEG on
the owner's six XZ-1 files.

#### `DV-12` · Neutral that matches Photomator
Added 2026-11-14 when the owner compared neutral with Photomator's conversion of the same ORF. Apple's
rendering is the reference: the curve is refitted to it, Nikon and Fujifilm get Apple's exposure offset,
the XZ-1 its colour, Olympus files their in-camera 3:2 frame, and luminance noise reduction is 0.4× the
slider. [Brief](briefs/DV-12.md).

**Acceptance:** every XZ-1 output 3648×2432, and its error against Apple's rendering within 0.002 of
the fit's.

#### `DV-13` · The camera's own distortion correction
Added 2026-11-15 when the owner saw the geometry of a 6 mm XZ-1 photograph differ from macOS's with lens
correction off. Olympus writes its distortion correction into every ORF (maker note `0x150A`); Apple and
the camera always apply it, and so will Develop, before the 3:2 frame. lensfun's XZ-1 profile corrects
about 1.8× too much, so its distortion is skipped for a file that carries its own. [Brief](briefs/DV-13.md).

**Acceptance:** geometry within 1.5 px rms of Apple's rendering on the owner's XZ-1 files at 6, 6.5 and
24 mm, in 4:3 and 3:2, with lens correction on or off.

#### `DV-14` · Detail like Apple's
Added 2026-11-18, the next item after DV-13. Measured against Apple's renderings, Develop's neutral lacked
a mild 1–4 px sharpening, and its fixed noise reduction smoothed clean low-ISO files far more than Apple's.
Noise reduction now scales with the noise measured in each photograph (25 is the XZ-1 at ISO 400), and the
neutral picture gets a band-limited output sharpening. X-Trans detail is a separate step. [Brief](briefs/DV-14.md).

**Acceptance:** on the owner's seven XZ-1 files and the D610, detail within 0.07 of Apple's and flat-area
noise within 0.75–1.25 of it.

#### `DV-15` · Panasonic RW2: the LX100
Added 2026-11-23 when the owner got a Panasonic Lumix LX100. rawler decodes its RW2 files and the neutral
develops them well, but nothing else did: `.rw2` was not a RAW extension, the metadata reader returned
nothing (an RW2's TIFF header says `U` where TIFF says `*`), portraits came out on their side, and the
camera's own distortion correction (IFD0 `0x0119`, 12.4 px at 10.9 mm) was ignored. [Brief](briefs/DV-15.md).

**Acceptance:** the date and orientation read on the owner's five RW2 files; geometry within 1.0 px rms of
the camera's JPEG at 10.9 and 14.9 mm.

#### `DV-16` · The LX100's black level
Added 2026-11-23 when the owner saw P1100539's neutral look nothing like the camera's picture. RW2 files
state their black 15 units low (128 for 143), which left a magenta cast: red/green 1.064–1.087 on grey
against the camera's ~1.0. A small fix by the architect. [Record](briefs/DV-16.md).

**Acceptance:** grey within 0.012 of the camera's JPEG on the owner's five files.

#### `DV-17` · A preview the size of the window
Added 2026-11-23 at the owner's request: Develop's preview sat in a 400 px column, about 165×250 px for a
portrait whatever the window. It becomes the screen's main column, with a draggable photographs panel and a
full-window Enlarge. [Brief](briefs/DV-17.md).

**Acceptance:** at least 520×520 at 1280×900 and 1150×700 at 1920×1080, measured in check:develop.

#### `DV-18` · The LX100's highlights and reds
Added 2026-11-29 when the owner found the LX100's neutral burning highlights and softening reds against
macOS. DV-12's calibration (+0.2 EV, +0.1 EV highlight lift) is a gain before a curve that clips at 1.0:
P1100560 clipped 12.5% of its frame against Apple's 0.6%. And the LX100 has no colour matrix: red chroma
a median 0.92 of Apple's, as low as 0.72. A highlight shoulder gives the top of the sensor's range back,
and a fitted matrix restores the reds. [Brief](briefs/DV-18.md).

**Acceptance:** clipping within Apple's + max(0.5, 15%) on all 20 of the owner's files, brightness RMS
≤ 0.08 EV, red chroma median ≥ 0.97 of Apple's, grey within 0.015.

**Done 2026-11-29.** Clipping as Apple's on all 20 files without the matrix (P1100560 12.5% → 1.3% with it),
brightness RMS 0.046, red chroma median 1.01. The owner accepted two misses: near-greys 2–4% cooler on five
files, and P1100550's reds at 0.83 (Review 3).

## Order

| # | Step | Why here | Who |
|---|---|---|---|
| 1 | DV-7 | The neutral defect blocks half of what the owner wants Develop for | agy |
| 2 | DV-8 | Speed for many files; it needs DV-7's output path settled first | agy |
| 3 | RS-3 | Small, wanted, independent | local model |
| 4 | RS-1 + RS-2 | Removal, with no user-facing gain beyond less to maintain, so it does not block Develop | agy |
| 5 | RS-4 | Check after removal | Claude |
| 6 | DV-6 | Already briefed | local model or agy |
| 7 | DV-9 | Needs a design note first | Claude, then agy |
| 8 | DV-10 | After lens correction, in pipeline order | agy |
| 9 | DV-11 | A defect the owner found on first use | agy |
| 10 | DV-12 | The owner's reference is Photomator, not the camera's JPEG | agy |
| 11 | DV-13 | A difference the owner saw against macOS at the wide end | agy |
| 12 | DV-14 | The last measured difference from Photomator on Bayer cameras | agy |
| 13 | DV-15 | The owner's new camera, an LX100 | agy |
| 14 | DV-16 | A colour cast on the LX100 | Claude |
| 15 | DV-17 | The owner found Develop's preview too small | agy |
| 16 | DV-18 | The owner found the LX100's highlights burned and its reds soft | agy |

agy runs only on Gemini Flash. One brief per step, a fresh conversation each time, and the credit
cost reported per brief.
