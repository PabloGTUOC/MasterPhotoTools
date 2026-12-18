# Known gaps

Things that are open in the code, as opposed to things awaiting a human — those are in
[`manual-verification.md`](manual-verification.md).

Nothing here is a `todo!()` or a silently swallowed error on a shipped path (G10). Each is a real
limitation, recorded where it was found rather than left to be rediscovered.

---

## Performance, measured

### §9.1 — the four performance targets, per machine

Re-measured 2026-08-20 in a release build on an Apple Silicon Mac. All four are met **there**;
that is a statement about a machine, not a verdict about the project.

| Target | Budget | Measured |
|---|---|---|
| 400-frame card scan | < 10 s | **32 ms** |
| Date scan of 500 library files | < 5 s | **8.4 ms** |
| Contact sheet from 200 images | < 20 s | **749 ms** |
| Resize and encode one 24 MP JPEG | < 150 ms | **97.8 ms** |

Two of those had never been measured. §9.1 states four targets and only the card scan and the
resize had benchmarks; the date scan and the contact sheet were added when this was re-measured.
All four assert only in a release build and print in debug — the targets describe optimised code,
and a debug figure is evidence of nothing.

**This entry previously read "Target 150 ms. Actual 203 ms", reported as a missed criterion.** That
figure was honestly taken, but on the Linux container the earlier phases were built on. It is 97.8
ms on the Mac the ingest actually runs on. Nothing was optimised to achieve that — the hardware
differs. If the number matters for the server, it needs measuring on the NAS.

The history is worth keeping: it was 463 ms with the `image` crate's encoder, and the mozjpeg
change ([`phase-reports/encoder-change.md`](phase-reports/encoder-change.md)) took 260 ms out of it.

The card scan's 32 ms is on 64×48 fixtures rather than camera files. **MV-8.7** exists to get the
real figure and warns that a slow reader may exceed the ten seconds.

---

## Missed acceptance criteria

### F1 — four of seven date tags cannot be read from a file

`nom-exif` 3.6 exposes `EXIF:DateTimeOriginal`, `EXIF:CreateDate` and a single collapsed QuickTime
`CreateDate`. It does **not** separately surface `QuickTime:CreationDate`, `Keys:CreationDate`,
`XMP:CreateDate` or `QuickTime:ModifyDate`.

F1's preference order is implemented and unit-tested at all seven positions; positions 3, 5, 6 and 7
simply cannot be populated from a real file. Whether that matters in practice is **MV-2.2** — if the
resolved date is right anyway, this stays a limitation; if it is not, it becomes a defect.

---

## Seams that work but grate

### Develop's film credit names the wrong engine for Qlick Lab's stocks

**Closed 2026-12-14 by QL-3c:** `BuiltinLookInfo` carries the stock's engine, and the credit names Qlick Lab
for its 40 stocks and spektrafilm for the 13 on Rollchrome's engine. Kept for the history.

Found in QL-3b's review (2026-12-14). The credit line in Develop's Look tab reads *"Film simulation: spektrafilm
(GPL-3.0) · film data CC BY-SA 4.0."* for every film look. Since QL-1b, 40 of the 53 stocks run on Qlick Lab's
engine and profiles (GPL-3.0-only), so for those the credit is wrong. It is hard-coded in `Develop.vue`; fixing it
needs the stock's engine in `BuiltinLookInfo` (`FilmStockInfo::engine` exists in `rollchrome-core`), a small step
of its own.

### No session discovery

**Closed 2026-11-14 by RS-1:** sessions went with Google Photos publishing
([`rescope-plan.md`](rescope-plan.md)). Kept for the history.

Specification §8 lists no endpoint that enumerates ingest sessions, so after a handoff the desktop
reports the session id in its handover panel and **a person copies the UUID into the web publish
screen**.

It works. It will grate on the fortieth card. The fix is a `GET /api/ingest/sessions` returning
recent sessions with their state — a small endpoint, but one the specification does not have, so
adding it is a decision rather than an omission (G11). See **MV-13.4**.

### A phone's day can be several tracks of the same name

When OwnTracks delivers a day's last position after that day was rolled up (it stops reporting when
the phone stops moving, and often sends the last fix the next day), the late fix becomes a second
track with the same name, `OwnTracks <date>`. On 2026-12-18 the NAS had 25 such days, one split
three ways: 120 reported tracks where 94 would do. **No position is lost and geotagging is
unaffected**; only the Timeline's track list carries the extra entries.

The fix was briefed as [OT-9](briefs/OT-9.md) and implemented on branch `ot-9` (`c09f5a3`, kept
locally, unreviewed). The owner withdrew it on 2026-12-18 as more complexity than the clutter
warrants. Anyone picking it up must read that brief's Goal first: a naive merge deletes those days'
positions from the Mac's timeline at the next sync, because sync pulls before it deletes and a
point belongs to the track that first contributed it.

### Nothing cleans the staging directory

**Closed 2026-11-14 by RS-1:** the handoff and its staging directory were removed, and
`STAGING_DIR` with them. Kept for the history.

Staged derivatives stay on the NAS after publishing. That is deliberate — it is what lets
`already_staged` work across restarts, so an interrupted publish does not re-transfer gigabytes — but
a NAS accumulating every card ever ingested is not a plan.

Deleting safely needs the ledger to know a file is published *and* that nothing else references it.
That is a retention policy, not a bug, and it belongs with Phase 14's deployment decisions.

### The desktop has no Firebase sign-in

`crates/desktop/src/credentials.rs` stores a refresh token in the macOS Keychain, but nothing
exchanges it for an ID token. The desktop's one use of the server — **timeline sync**, which pulls
the phone's positions (`docs/timeline-sync-plan.md`) — therefore authenticates with §5.3's documented
break-glass `ADMIN_TOKEN`, carried in `ServerSettings.auth_token`. (Until 2026-11-14 the card handoff
used it too; RS-1 removed the handoff.)

It is configuration rather than code. When sign-in is wired, the same field carries the ID token and
nothing else changes.

### A date repair on the NAS writes files it cannot confirm, and nobody knows why yet

**Found 2026-09-14 on the deployed server.** Thirty-nine photographs were
scanned and shown as *no metadata*; applying a manual date answered *"Nothing to
do: nothing matched. If the files are inside a subfolder, tick Include
subfolders."*

Two things were wrong, and only one is fixed.

**Fixed: the report.** `verified_count` was passed to `tools::summarise` as
"done", so files written but not confirmed counted as zero, and zero read as
"nothing was a candidate" — advice about subfolders that was wrong about files
that had been written. `f1_dates::report` now distinguishes them and both
transports use it, so an unconfirmed write reads *"0 redated and verified, 39
written but not confirmed (…)"* with the reason attached.

**Also fixed: the write reported success having written nothing.** The job rows
gave it away — `total=39, progress=39`, no failures, no skips — so all
thirty-nine files were attempted and none was written. `ExifWriter` sent
exiftool's stderr to `/dev/null` and waited for `{ready}`, reading past
everything else. **exiftool exits zero and carries on when it refuses a file**:
it prints `0 image files updated` on stdout and the reason on stderr, and both
were discarded. Every refusal was therefore a success.

The driver now frames stderr with `-echo4`, keeps what both streams said, and
`confirm_written` turns "no file updated" into a failure carrying exiftool's own
sentence. Asserted with a file exiftool will not write.

**Answered, 2026-09-14, by running exiftool in the container by hand:**

```
Error: Error creating file: …/R1-02646-0000.JPG_exiftool_tmp
```

**The folder, not the photograph.** Rewriting a tag writes `NAME_exiftool_tmp`
beside the original and renames it over the top, so what decides is whether the
container may *create a file in that directory*. The library's top level is
`root:users` and group-writable; that subfolder and its files are `root:root`,
left by a copy made as root, and uid 1000 cannot write there. Nothing about the
library's own permissions said so.

`--check` now samples the library's folders and names the first one the
container could not create a file in, with the `chown`/`chmod` that fixes it —
the question is asked before a deploy rather than discovered by thirty-nine
failed repairs.

**Closed the same day.** The library was given to `pablo:users` with `2775` on
its folders, and the repair then redated and verified every file. Nothing in
the code was wrong about writing; three things were wrong about *saying what
happened*, and all three are fixed: a refusal reported as success, a written-
but-unconfirmed file counted as nothing, and a failure reported without its
reason.

### `check:ingest` part 3 measures the folder screen

**Retired 2026-11-14 by RS-1:** parts (2) and (3), bulk actions and the publish gate, were removed with
the features they measured. `check:ingest` is part (1), the 400-shot grid, alone.

Its part (3) — *Publish is unreachable until a dry run has been reviewed* — loaded the built
`/publish` and waited for a button named exactly `Publish`, then for `[data-testid="gate-explanation"]`.
`c960e68` made the screen the publishing folder: the button became **Publish and empty** and the
explanation lost its test id. The check timed out after thirty seconds; parts (1) and (2), the
shot grid and bulk actions, still passed and printed their numbers.

Closed 2026-09-29: amended to the folder screen because the rule it guards (§9.2 rule 3: Google
Photos cannot delete, so publish must be unreachable before review) applies to the folder workflow
just as it did to card handoff sessions. The check targets the new button names (`Publish and empty`,
`Publish N and empty`), asserts the gate explanation, and verifies the button relocks if the
folder is edited after review.

---

## Deliberate limits

### CR3 is declined

F14 puts Canon's CR3 out of scope: it is an ISO-BMFF container rather than a TIFF-based one and needs
separate handling. `RAW_EXTENSIONS` omits it and a test asserts the omission. A CR3 on a card is
reported as underivable — **MV-10.5** confirms that reads as a clear message rather than a crash.

### The RAW list goes beyond F14's

F14 names DNG, NEF, ARW, CR2 and RAF. `media::raw::RAW_EXTENSIONS` also takes ORF and, since DV-15
(2026-11-23), RW2, because the owner shoots an Olympus XZ-1 and a Panasonic LX100. The specification is
not edited (G9). An RW2's metadata is read by changing its `U` header to TIFF's `*` in memory, up to the
file's RawDataOffset; width and height stay 0 for it ([DV-15](briefs/DV-15.md)).

### Rung 3 sends Fujifilm X-Trans files through a Bayer demosaic

Rung 3 is rawler's own development, the only rung on the Linux server. rawler 0.7.2 has no X-Trans
demosaic, so `RawDevelop` puts a Fujifilm RAF through PPG, a Bayer algorithm. What that produces
has not been looked at. It matters only for a RAF with no usable embedded preview, which rungs 1
and 2 normally supply. Found while briefing Rollchrome's DV-1 (2026-11-06), which writes an X-Trans
demosaic of its own. Whether PhotoTools should use it is open.

### Rung 3 has never produced an image in a test

A RAW stub with no embedded preview also has no sensor data, and synthesising a real mosaic means
implementing a camera's raw format — a much larger piece of work than the rung it would test. What
*is* asserted is that rung 1 correctly declines and the ladder moves on. **MV-10.4** is the judgement
about whether rung 3's output is usable at all.

### Rung 2 is compiled out on Linux

`sips` is invoked only under `#[cfg(target_os = "macos")]`. Away from macOS the rung reports "not
applicable" rather than failing, which is why rung 3 exists. **MV-10.3**.

### `exiftool` is found by searching, not by configuration alone

Every metadata write shells out to `exiftool` (§2.6), and a `.app` launched from
Finder inherits launchd's `PATH`, which has neither Homebrew nor MacPorts on it.
Rather than require `EXIFTOOL_PATH` to be set for the bundle to work at all,
`media::meta::exiftool_program` tries `PATH` and then four known locations.

The limit is that the list is a list: an `exiftool` installed somewhere else —
a manual build in `~/bin`, a Nix profile — is not found, and `EXIFTOOL_PATH` is
the answer. Searching `~/bin` and the like was rejected as guessing at somebody
else's machine. Documented in [`deployment.md`](deployment.md).

### The application icon is real, and smaller than macOS wants

`crates/desktop/icons/` held a 0-byte `icon.icns`, a 0-byte `icon.ico` and a
single-pixel `icon.png`. Referencing the empty `.icns` aborts the application at
launch — Tauri sets the dock icon through `NSImage::initWithData(..).expect(..)`
and a panic there cannot unwind — so `bundle.icon` listed only the three blank
PNGs, and **bundling failed outright**: `Failed to create app icon: CRC error`.

Closed 2026-09-14 with an icon supplied by the user (`docs/Icon.png`), from
which `cargo tauri icon` generated the set. The `.app` and the `.dmg` now build.

Two things about that image are worth knowing rather than discovering:

- **It is 292×292**, and the largest macOS slot is 1024. Everything is upscaled
  from it, so Finder's icon view and Get Info show a soft icon. A 1024×1024
  source and one command replace the whole set.
- **It has no alpha channel.** A macOS icon is normally a rounded shape on
  transparency; this is a full square with the rounded form drawn inside it, so
  the Dock shows a square tile. That is a choice about how the application
  looks, not a defect, and it is the user's to make.

**MV-14.1** can now be run.

---

## Places the implementation goes beyond the specification

Recorded because a reader comparing the two should not have to work out which
of them moved.

### The image tools discarded every tag until they were told not to

F4, F6, F7 and F8 each decode a photograph, write a new one, and — until this
was found — carried **no metadata at all** onto the output. Not the capture
date, not the camera, not the GPS position. The specification does not say they
must; F14's derivation is the only place it is spelled out, and that one always
copied.

It surfaced through Google Photos. A split frame published from the publishing
folder was filed under the day it was uploaded, because a JPEG with no
`DateTimeOriginal` leaves Google nothing else to date it by. The same silence
had been discarding the positions the Geotag tab writes: geotag a photograph,
border it, publish it, and the location was gone.

`tools::carry_metadata` now runs after every such tool, through one `exiftool`
for the batch (G4). Three tags are **not** copied verbatim, because they
describe the pixels rather than the photograph: `Orientation` is reset for the
tools that decode oriented (`f4`, `f6`, `f7`) and kept for the one that does not
(`f8`); `ExifImageWidth`/`Height` are set to what was actually written; and the
embedded thumbnail is dropped rather than carried, since it is a preview of the
image before the tool ran.

**The contact sheet (F5) is excluded on purpose.** It is made from dozens of
photographs, so there is no single source to inherit from.

A failure to copy is reported against that output rather than failing the run:
the image is written and usable, and losing it because its metadata could not be
carried would be the worse outcome.

### The two screens are the workflow, not the specification's pipeline

§2.3 and Phase 13 describe an Ingest screen that scans, validates, remediates
in bulk, derives and hands a session to the server, and a Publish screen that
takes that session. Both now do less, and something else does the rest
(`docs/workflow-plan.md`):

- **Ingest reports and copies.** It checks size, resolution, date and location,
  says what needs doing and which tab does it, and copies the frames that
  passed to a folder. Bulk remediation (F13) came off it: a screen that both
  diagnosed and repaired duplicated the Dates tab, and now the Geotag tab too.
- **RAW to JPEG (F14) is a tool tab.** It was a button on the card screen and
  the only way in the application to derive a JPEG; it is now pointed at a
  folder, which is where the photographs are by the time anybody wants one.
- **Publish is the publishing folder.** The session field is gone.

**Updated 2026-11-14 (RS-1):** the withdrawn code is gone — `ingest::handoff`,
`ingest::staging`, `ingest::remediation`, `BulkActions.vue` and the routes and
commands behind them — and so are the RAW to JPEG tab (RAW development is
Rollchrome's Develop) and the Publish screen. The owner dropped Google Photos
publishing outright, so MV-16 no longer gates anything.

MV-13.3 and MV-13.4 are retired rather than done: their subjects no longer
exist. MV-13.4 asked whether typing a session id between two screens was good
enough, and the answer was no.

### Publishing takes a folder, where §6.3 takes a card session

**Retired 2026-11-14 by RS-1:** Google Photos publishing was removed, both roads with it
([`rescope-plan.md`](rescope-plan.md)). The `published` and `sessions` tables stay in the schema so a
NAS database keeps its history; nothing reads or writes them. Kept for the history.

The specification's road to Google Photos is one road: the desktop hands a
card to the server as a session, and F15 publishes that session. `plan_publish`
takes a manifest, a `SessionPlan` and an arrival report; `dry_run` records
itself against a `session_id`; F16's ledger is keyed on the source hash carried
in a manifest entry.

Publishing now also takes **a folder**, because every tool this application has
— geotag, TIFF to JPEG, borders, split — sat beside that road rather than on it,
and there was nowhere in the pipeline to change a photograph before publishing
it. With an API that cannot delete, publishing first and fixing afterwards is a
duplicate rather than a recovery.

Planned in [`publish-folder-plan.md`](publish-folder-plan.md) and reported in
[`phase-reports/publish-folder.md`](phase-reports/publish-folder.md).
`SPECIFICATION.md` was not edited (G9).

Three consequences a reader comparing the two documents should know:

- **Deduplication answers a weaker question on this road.** F16 keys on the
  bytes the camera wrote, so a row means "this photograph has been published".
  A folder holds files that have been through the tools — and geotagging
  rewrites a file — so a folder publish can only key on the bytes it uploaded:
  "this file has been uploaded". Migration 8's `published.key_kind` distinguishes
  them, and what actually prevents double-publishing is that a successful
  publish empties the folder.
- **§7 lists neither `published.key_kind` nor `sessions.folder`**, as it lists
  neither `published` nor `sessions` themselves (recorded separately below).
- **Both roads are live.** The session road goes unused the moment Ingest stops
  handing off, but it is not deleted until folder publishing has met real
  photographs (MV-16). Two roads to publishing is a bad end state and a
  deliberate intermediate one; the change that retires the session road also
  retires the MV-11 items covering it.

### The Geotag tab is not in the specification at all

`SPECIFICATION.md` mentions neither GPS, geotagging, GPX nor location. The whole
of `tools::geotag`, the `tracks` / `track_points` / `point_conflicts` tables in
migration 7, seven server routes, seven Tauri commands, seven `ApiClient`
methods and the `/geotag` route in both front ends are outside it.

Built at the user's explicit request, planned in
[`geotag-plan.md`](geotag-plan.md) before any code was written, and reported in
[`phase-reports/geotag.md`](phase-reports/geotag.md).

**No F-number was invented.** A fabricated `F19` would make the code look as
though the specification had asked for something it never did, so the module is
named for what it does and its doc comment says plainly that it is beyond the
specification. The specification was not edited (G9).

Two consequences a reader comparing the two documents should know:

- §7's data model does not list these three tables, as it does not list
  `published` or `sessions` (recorded separately below).
- §2.5's module list does not include `tools::geotag`. It sits under `tools`
  because that is where the archive operations live, and it behaves like one:
  the same `Tool` trait, the same plan-then-apply, the same job.

### The Timeline tab, and points that were never recorded

`SPECIFICATION.md` mentions neither maps nor location, so the Timeline tab is
outside it on the same terms as Geotag: planned in
[`timeline-plan.md`](timeline-plan.md) before any code, no F-number invented, the
specification not edited (G9, G11).

It adds migration 10 (`tracks.source`), three ledger queries, four server routes,
four Tauri commands, four `ApiClient` methods, and the `/timeline` route in both
front ends.

**The part worth a reader's attention is not the tab; it is what it puts in the
library.** `join.rs` promised that every position it writes was *recorded by the
phone*. A point placed on a map is not a recording — it is the photographer
asserting where they were — and that promise is why the module could be trusted.
Rather than quietly break it, the claim is now stored per import and shown
wherever a position is shown: **recorded**, **placed by hand**, or **inferred**
(Google's place visits, which Stage B will import). `join.rs`'s doc comment is
amended to the accurate version: every position is one somebody recorded or
asserted, and none is computed.

The arithmetic prohibition is untouched. A span becomes two real points, one at
each end, and nothing between them is interpolated.

**Stages B and C of that plan are not built**: importing Google's location
history is not in this build, and the plan says what is still unknown about its
format.

### Google's Timeline import reads one format, and the history it wants is elsewhere

`tools::geotag::google` reads the **phone's** Timeline export: a JSON array of
`visit`, `timelinePath` and `activity` segments. It arrives through
`library::read_track`, which picks the reader by looking at the file, so a
Timeline export imports exactly as a `.gpx` does — same preview, same conflict
rules, same library, no second screen.

Every position from it is **`inferred`**: Google's reconstruction, snapped and
smoothed and probability-scored, not a fix a device recorded. `activity`
segments are read past — their endpoints repeat moments a visit or a path
already describes, at different rounding, so reading them would make one import
disagree with itself at hundreds of instants.

**Two limits, both about the data rather than the code:**

- **Takeout's older shape is not read.** `Records.json` and
  `Semantic Location History/` are what an account still holds server-side
  produces; this account's were deleted in the December 2024 migration
  (`timelineDeletionTime`), so there was nothing to test a reader against. The
  detector refuses them by name rather than half-reading them.
- **A phone's export holds what the phone holds.** The real one measured here
  covers 1 April to 14 September 2026 — 11,490 positions across 167 days — while
  the account's Timeline began in 2012. The rest sits in an end-to-end encrypted
  backup that only a signed-in device can decrypt, and may no longer exist at
  all. **Photographs older than the export still need a placed point**, which is
  what the Timeline tab's pin is for.

### Leaflet, and the one outbound request in this application

[G8] `leaflet` (~40 KB gzipped, MIT) is bundled into both front ends for the map.
It is the first dependency beyond §2.6 in the front end, and the reason is in
[`phase-reports/timeline.md`](phase-reports/timeline.md).

**Map tiles are the only thing either application fetches from a third party.**
They come from OpenStreetMap, attributed on the screen, and `VITE_TILE_URL`
overrides the host. Tiles that will not load are a state and not an error: a grey
map, a notice, and every coordinate field still works — which is what makes the
tab usable on a Mac with no network, the condition MV-7.3 already cares about.

### The two timelines are synced, and only the timeline is

The Mac and the NAS each hold a library and neither is the authority. Sync
(`docs/timeline-sync-plan.md`) carries **geopositions only**: tracks, the fixes
they contribute, the decisions recorded about instants in dispute, and
deletions. Cards, shots, sessions, publishes, jobs and settings stay where they
were made, because they are records of *what one machine did*.

Migration 11 adds `deleted_tracks`, without which sync resurrects: delete a bad
track on one machine and the other hands it back on the next run.

Three things a reader should know:

- **The desktop drives.** A NAS cannot open a connection to a laptop that is
  asleep or on another network, so the server is passive — it answers what it
  holds and accepts what it is given. There is no sync button in the web
  application and there should not be one.
- **A track keeps the date the machine that first imported it gave it.** The
  receiver does not stamp its own clock, because `imported_at` is what a
  tombstone is compared against: two clocks a few seconds apart would otherwise
  make a deletion read as older than the copy it is meant to remove, and that
  deletion would silently never happen. Found by a test, not by reasoning.
- **Conflicts stay conflicts.** A received track goes in through
  `commit_import` like any file: an instant already held is recorded as a
  disagreement, never overwritten because it arrived later. The origin's
  decisions travel with it so both sides settle the same way.

**Not built:** any automatic retry, a background timer, or three-way sync
between more than two machines. Startup and a button cover the case.

### A phone reports its own positions, through the one unguarded route

`docs/owntracks-plan.md`, built. OwnTracks posts each fix to
`POST /api/timeline/owntracks`; arrivals wait in `device_fixes` (migration 12)
and become that day's track two hours after the local day ends.

**It is the second route Firebase does not guard**, `/api/health` being the
first, because a phone has no Firebase session. What that costs, and what holds
it:

- Its own credential — `OWNTRACKS_USER` and `OWNTRACKS_TOKEN`, sent as HTTP
  Basic and compared in constant time. **Either unset refuses everything**, with
  no default and no "allow when empty": the route is reachable from the public
  internet through the Cloudflare tunnel.
- A 64 KB body cap, six fields read, and nothing else it can do. No path, no
  filesystem, no query, nothing to read back. **The worst a stolen token buys is
  false positions in the timeline** — which is why arrivals stage rather than
  joining the library directly, and why the credential is separate from the one
  every other route uses.
- A Firebase token is *not* accepted here, and this token is accepted nowhere
  else. A test asserts both directions.

Three decisions worth knowing:

- **The instant is `tst`, when the fix was taken — never when it arrived.** A
  week of catch-up after a phone was abroad lands on the right days.
- **Nothing is dropped for being inaccurate.** OwnTracks reports the radius it
  trusts a fix to; a poor fix is still where the phone believed it was, and the
  matcher already shows the age of a fix rather than pretending to certainty. A
  threshold nobody can choose in advance belongs on a screen, not in an importer.
- **Which day a fix belongs to is local**, so it follows `TIMELINE_OFFSET_MINUTES`.
  An evening in Berlin is the same day as that morning; UTC disagrees for two
  hours of it.

**Not built:** decrypting OwnTracks' end-to-end encrypted payloads (the
connection is already HTTPS), more than one device, and any live "where are you
now" view.

### `EXIFTOOL_PATH` was set by a test, and raced every other test

Fixed rather than recorded, and kept here because the shape recurs. A test set
the process-wide `EXIFTOOL_PATH` to prove that a wrong path is reported rather
than ignored. Every metadata write reads that variable, and the tests in that
binary run in parallel — so about one run in ten, some *other* test failed with
"EXIFTOOL_PATH is set to \"/nowhere/exiftool\"".

`media::meta::exiftool_program_with` now takes the configured value as an
argument and `exiftool_program` reads the environment and delegates, so the test
asserts the same two claims with no global state. A flaky suite is worse than
the bug it resembles: it teaches people that a red run means nothing.

### The resolution ceiling defaults to off, where §F12 sets 10 MP

§F12 gives two independent ceilings — `max_megapixels` (10) and
`max_output_bytes` (10 MB) — and both are still implemented and still tested.
What changed is the default: `max_megapixels` is now **0, meaning no ceiling**.

What matters for publishing is the size of the file. A 40 MP frame that already
fits inside the byte cap is a frame worth keeping whole, and resizing it to
10 MP throws away three quarters of it to satisfy a limit nothing is enforcing.
Setting `MAX_MEGAPIXELS` restores a ceiling, and the Ingest screen offers both
per card, so one roll can differ from the installation's default.

Zero is handled explicitly in the three places that consult it — validation
(F12), derivation (F14) and remediation (F13) — rather than merely documented:
computing a scale from a ceiling of zero would otherwise reduce every image to a
single pixel.

Tests that exercise the resolution rule now **state** the ceiling they are
testing instead of inheriting it. The assertions are unchanged; a test of
behaviour at ten megapixels sets ten.

### F7's canvas is configurable, where the specification fixes it

§F7 describes "a fixed white canvas": 3000 px wide, a 50 px minimum margin, a
2% corner radius. The word doing the work is *fixed* — the reason for fixing it
is that a set of prints then looks like a set, and every post is framed
identically.

`BorderStyle` now carries the canvas colour, width, margin and radius, and the
UI offers all four. **The defaults are the specification's values**, so an
untouched run produces exactly what §F7 describes, and a test asserts that.
What the specification guaranteed, the operator now has to choose to keep.

Requested deliberately. One implementation detail worth recording: the rounded
corners are blended against the canvas colour rather than against white, which
the fixed version could hardcode. A dark canvas blended against white shows a
pale fringe around every photograph, and that is the only place the change is
visible if it is done carelessly — a test covers it.

### Dependencies beyond §2.6

G8 asks for the reason, not just the addition.

| Crate | Where | Why |
|---|---|---|
| `base64` | `server`, `desktop` | F4's preview carries three images across a process boundary — an HTTP response or a Tauri command result — and both front ends put them straight into an `<img src>`. Data URLs avoid a second round trip per image, and a preview that needed three more requests for something looked at once would be worse. |
| `image` | `server`, dev only | One test builds a two-panel fixture with a known divider so the preview route can be asserted against a real image rather than a fabricated JSON body. |
| `tauri-plugin-autostart` | `desktop` | Launch at login (build plan Phase 14). §2.6 names no mechanism and the macOS one is a LaunchAgent. |
| `ort` `=2.0.0-rc.13` | `rollchrome-core` (was `core` until RC-1), optional (`segment`), enabled by `rollchrome-desktop` | Automatic subject and sky masks through ONNX Runtime (edit plan ED-22, ED-23); the owner's choice. Raised the MSRV to 1.88. Details and the two models' hashes in [`rollchrome/phase-reports/edit-round-3.md`](rollchrome/phase-reports/edit-round-3.md). |
| `spektrafilm-core`, `spektrafilm-gpu`, `spektrafilm-math` | `rollchrome-core`, optional (`film`), enabled by `rollchrome-desktop` and `rollchrome-cli` | 18 simulated film stocks for Develop (DV-4), bringing `wgpu` for hardware-accelerated preview/export and BLAS (`accelerate-src` on macOS, `openblas-src` on Linux) for spectral math. |
| `libc` | `rollchrome-core` | Develop runs as many photographs at once as fit in half the machine's memory (DV-8), and `sysconf` is how a POSIX system says how much it has. Already in the tree through other crates. |
| `quick-xml` | `rollchrome-core` | Reads the lensfun lens database shipped in `data/lensfun/` for Develop's lens correction (DV-9). Already in the tree through another crate. |

### Linux CI build with OpenBLAS unverified locally

On Linux, spektrafilm links against OpenBLAS. In `crates/rollchrome-core/Cargo.toml`, `[target.'cfg(target_os = "linux")'.dependencies] openblas-src = { version = "0.10", optional = true, features = ["system"] }` is included under the `film` feature, and `.github/workflows/ci.yml` installs `libopenblas-dev`. Local development and verification were conducted on macOS using Apple's Accelerate framework; the Linux OpenBLAS CI build was not verified on a local Linux installation.

### F5 has a film-strip layout the specification does not describe

§F5 asks for a grid proof sheet: uniform cells, filename captions, a
configurable column count. That is still what `ContactSheetParams` defaults to
and what every F5 test asserts.

Added beside it is a `Filmstrip` style — frames laid out as cut strips of 35mm
with rebate, perforations and frame numbers printed on the edge, five frames to
a strip. The geometry is the real film's, scaled from the frame width: 36×24 mm
image, 5.5 mm rebate, 2 mm between frames, perforations 2.79×1.98 mm on a
4.75 mm pitch. Strips are cut to the frames they hold, so a roll of four does
not leave a fifth slot of bare film.

**The desktop and web UI default to it**, which is the part that departs from
the specification rather than merely extending it — the underlying tool still
defaults to `Grid`. Requested deliberately; recorded here so the divergence is
visible rather than discovered.

Two decisions inside it worth knowing. A portrait frame is fitted whole into
the 3:2 gate with film base either side rather than cropped to fill, because a
proof sheet that crops is one you cannot judge a frame from. And the
perforations run at a fixed pitch independent of where the frames fall, which
is how film is manufactured and why they do not line up with the frame edges.

---

## Places the specification is incomplete or contradicts itself

### F13, F14, F15 and F16 no longer describe the system

The owner rescoped the project on 2026-11-13 ([`rescope-plan.md`](rescope-plan.md)): editing is left to
the open-source editors, and Google Photos publishing was dropped. RS-1 removed F15 (publishing), F16
(the handoff and its deduplication), F13's bulk remediation and F14's RAW to JPEG tab. F12's
validation stays as Ingest's status report, and F14's derivation code stays because validation uses it.
`SPECIFICATION.md` is not edited (G9); this entry is where the difference is recorded.

Recorded rather than resolved by editing it (G9).

### §9.3's `distroless/cc` base cannot run §2.6's `exiftool`

§9.3 specifies a `distroless/cc` base for the server image. §2.6 makes `exiftool` the one permitted
external binary and requires it for every metadata **write**, and two shipped server routes perform
one — `POST /api/tools/dates/fix` (F1) and `POST /api/ingest/derive` (F14).

`exiftool` is a Perl program. `distroless/cc` carries a C runtime and no interpreter, so on that
base both routes fail at their first write: a capability the API offers and the image cannot honour.

The image is `debian:bookworm-slim` instead, recorded in
[`phase-reports/phase-14.md`](phase-reports/phase-14.md). The alternative was withdrawing two
specified routes from the server build, which is a larger decision than a base image.

### §2.2 has the server serving the web UI, and no phase implemented it

"Web UI | Vue 3 | **Served by `phototools-server`**" (§2.2), but the router had no static route, and
`tower-http`'s `fs` feature was enabled in `crates/server/Cargo.toml` and unused — so the front end
existed, was built by CI, and had nothing to serve it outside Vite's development server.

Closed in Phase 14 rather than left: the deployed container is the first place it would have
mattered, and it would have read as "the deployment is broken" rather than as an unimplemented line
of the specification.

### F7 trims a pixel from every edge, trimmed or not

§F7's step 1 reads "up to a maximum of 40 px, plus a 1 px safety inset".
`trim_dark_edges` applies that inset to all four sides unconditionally, in the
`Bounds` it returns — so a photograph with no dark edge anywhere still loses one
pixel from each side. A test pins it deliberately (`bounds.right == 59` on a
60-wide buffer with nothing dark on the right), so this is somebody's reading of
the wording rather than an oversight.

It was invisible while the canvas was fixed, because the photograph is rescaled
to fit regardless. It is visible now: `ImagePlusMargin` promises the photograph
untouched, and with the trim on the output is two pixels smaller in each
dimension than the arithmetic says.

Both readings of "plus a 1 px safety inset" are defensible — a safety margin
around a trim that happened, or an unconditional inset. Left as it is, and the
inset can be avoided by turning the trim off. Deciding it belongs with whoever
owns the specification (G9).

### §7 lists neither the `published` nor the `sessions` table

F16 asks for "a SHA-256 ledger of every file it has published" in as many words, and §8 has session
URLs — but §7's data model has neither table. §7 does list `publishes`, which is keyed by `shot_id`
and holds Phase 12's state machine; a key that is a shot on one particular card cannot answer *"have
I published this photograph before?"* for a card that has been reformatted since.

Both tables exist, added in migrations 4 and 5.

### §2.6 and F14 disagree about `sips`

§2.6 calls `exiftool` "the one permitted external binary". F14 explicitly permits `sips` for the
macOS ImageIO rung. Taken as F14 winning, being both more specific and later — but if §2.6 is meant
absolutely, rung 2 has to become `objc2` FFI bindings, which is real work and untestable until it
runs on a Mac.

### §6.3's three publish states cannot express "sent, no answer"

`pending → uploaded → created` has no room for a `batchCreate` that left and whose response never
came back. A fourth state, `creating`, was added: the row is written **before** the call, so a
process that dies mid-flight leaves evidence.

Three states would have forced a choice between retrying (duplicating any photograph Google did
create, which the API cannot delete) and marking it failed (losing one silently). Both are wrong, so
the shots sit as unconfirmed for a person to check — §9.2 invariant 6 applied literally.

---

## Not yet built

**WF-5 was done by RS-1 (2026-11-14)**, with one difference: the desktop's server
connection stays, because timeline sync uses it. The rest of the rescope —
lens correction and capture sharpening in Rollchrome — is in
[`rescope-plan.md`](rescope-plan.md).

Everything else is built. What remains is
[`manual-verification.md`](manual-verification.md) — the checks needing a Mac, a
camera, a NAS, a Google account or somebody's judgement.
