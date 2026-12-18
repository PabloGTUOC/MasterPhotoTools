# `OT-9` · A late position joins its day's track

> **Status:** **withdrawn** by the owner, 2026-12-18, before review: the split days are clutter, not
> lost data, and not worth the added complexity now. agy's implementation is on branch `ot-9`
> (`c09f5a3`), unreviewed; the gap is recorded in [`known-gaps.md`](../known-gaps.md).
> **Plan:** [`docs/owntracks-plan.md`](../owntracks-plan.md), step `OT-9` (new; amends OT-3) · **Branch:** `ot-9`, cut from `main` after this brief

One file per piece of work, three sections, filled in turn: the architect briefs, the implementer
reports, the architect reviews. If changes are requested, the implementer reports again under a new
heading and the architect reviews again — nothing is deleted, so the file is the whole history.

---

## Brief

### Read first

- `CLAUDE.md`: **Ground rules** (G1–G11) and **Gates**. They apply to every line of this work.
  **G7 matters most here:** this touches the code that turns the phone's positions into the
  timeline, and it is the owner's real location history. No existing test is changed, loosened or
  removed.
- `docs/owntracks-plan.md`, OT-2 to OT-4: how reported positions are staged and rolled up.
- `docs/timeline-sync-plan.md`: how the Mac and the NAS keep the same timeline, and why deletions
  are remembered (tombstones).
- `crates/core/src/tools/geotag/owntracks.rs`: `roll_up`, `roll_up_due`, `GRACE_SECONDS`.
- `crates/core/src/tools/geotag/library.rs`: `TrackFile`, `commit_import`, `diff`.
- `crates/core/src/tools/geotag/sync.rs`: `plan`, `run`, `receive`, `TimelineRemote`.
- `crates/core/src/ledger.rs`: `record_track_import`, `delete_track`, the `track_points` table
  (one row per instant, attributed to the **first** import that contributed it).
- `crates/server/src/api.rs`, `timeline_deletions` (around line 976).

### Goal

The phone (OwnTracks) stops reporting when the owner stops moving, and its last position of the
day is often delivered the next day, after that day has already been rolled up into a track. Today
that late position becomes a **second track with the same name** (`OwnTracks 2026-12-16`, 1 point,
beside the 44-point one). On the owner's NAS this has already happened on **25 days** (one of them
three times): 120 OwnTracks tracks where there should be 94. The positions themselves are all
there and geotagging works; the Timeline's track list is cluttered, and it gets worse every week.

After this step **a day reported by the phone is one track.** When a day that already has a
reported track receives more positions, the server writes one new track holding everything the
day's existing reported tracks held plus the new positions, and retires the old ones. Days that are
already split are merged the same way on the next hourly run, so the existing 25 heal themselves.

**The constraint that shapes everything below: no position may be lost, on either machine.** A
point in `track_points` belongs to the track that first contributed it, and deleting a track
deletes the points attributed to it. So "import the merged track, delete the old ones" loses
positions unless the deletion is followed by re-attributing them. Worse, the **Mac** receives this
change by sync, which pulls first and deletes after (`sync::run`): it pulls the merged track (every
point already held, so all of them stay attributed to the old tracks), then applies the tombstones
and deletes the old tracks **with their points**. Done naively, this step would silently erase those
days from the Mac's timeline. The re-attestation below exists to stop that, and the sync tests
below prove it.

### Change

**1. `crates/core/src/tools/geotag/library.rs` — forgetting tracks without losing what others attest.**

Add `pub fn forget_tracks(ledger: &Ledger, tombstones: &[Tombstone]) -> Result<ForgetResult, Error>`
(`Tombstone` is `sync::Tombstone`; move it here or re-export, your choice, but there is one type).
It:

1. deletes each listed track by `Ledger::delete_track(id, deleted_at)`, unchanged: the points
   attributed to it go, the tombstone is written with the given date;
2. then **re-attests**: for every track still held whose `first_fix..=last_fix` overlaps the span of
   any track just deleted, and whose GPX text is stored, parse that text and insert every point
   whose instant is **not held at all** in `track_points`, attributed to that surviving track.
   Instants that are held are not touched (no overwrite, no conflict record): this only fills holes.
   It does not rewrite the surviving track's `tracks` row.
3. returns how many points were deleted and how many were re-attested.

The overlap span of a deleted track must be read **before** it is deleted.

Re-attestation needs a ledger method that inserts points only where the instant is absent
(`INSERT OR IGNORE INTO track_points`), and `forget_tracks` must run in **one transaction** (the
deletions and the re-attestation together). Today `delete_track` and `record_track_import` each open
their own `unchecked_transaction`, and SQLite does not nest them: add what is needed in `ledger.rs`
(for example `_in(&Transaction)` variants, or a single method that does the whole sequence) without
changing the behaviour or the signature of the existing public methods.

**2. `crates/core/src/tools/geotag/owntracks.rs` — one reported track per day.**

A track is **a reported day track** when all three hold: `creator == "OwnTracks"`,
`source_path` starts with `(reported by `, and `name == format!("OwnTracks {label}")` for a
`YYYY-MM-DD` label. Nothing else is ever merged or deleted by this step. (The owner's library holds
three tracks with creator `OwnTracks` imported by hand from `.gpx` files on the Desktop; they must be
left exactly as they are.)

Change `roll_up(ledger, day, offset_seconds, now)` so that, for the day's label:

- **No reported track for that label exists:** as today. Byte-identical output, same id.
- **One or more exist, or fixes are staged:** build the day's point set as
  - every point in the stored GPX text of each existing reported track for that label, oldest
    `imported_at` first, an instant already taken keeping the earlier track's version;
  - then the staged fixes for the day, each only where its instant is not already in the set;
  - sorted by `at`, written with `gpx::write` under the same name and creator as today, imported
    with `commit_import(…, Resolution::KeepExisting, &[], now)`, `source = Recorded`;
  - then every existing reported track for that label **whose id differs from the merged track's
    id** is retired with `forget_tracks` (tombstone dated `now`), which re-attests the merged
    track's points;
  - then the staged rows are cleared, as today, last.

  The import, the forgetting and the clearing are **one transaction**: either the day is merged and
  the staging cleared, or nothing changed. If you cannot make it one transaction, stop and say so in
  the report instead of shipping a sequence.
- **Exactly one reported track exists and nothing is staged:** do nothing. Its id must not change.
- If any existing reported track for the label has **no stored text**, leave that day alone
  entirely: return without importing or deleting, and log it (`tracing::warn!`) with the day. The
  staged fixes stay staged.

Change `roll_up_due` so that, besides the days with staged fixes that are due, it also processes
every label that has **more than one** reported track (the existing split days), whatever its age.
Rolling up a day twice, or running `roll_up_due` twice, must change nothing the second time.

Extend `RolledUp` with `replaced: usize` (how many earlier tracks the day's new track retired), and
update the module and function comments: the paragraph that today says a late fix "produces a
second, amended track" is now wrong.

**3. `crates/core/src/tools/geotag/sync.rs` — deletions received by sync re-attest.**

In `run`, the `delete_here` step calls `library::forget_tracks` with the remote's tombstone dates
instead of calling `delete_track` per id. The order of `run` stays as it is (pull, push, delete
here, delete there).

**4. `crates/server/src/api.rs` — the server's handler for deletions sent by the Mac.**

`timeline_deletions` calls `library::forget_tracks` instead of looping over `delete_track`, and
reports both counts (`points_removed`, plus a new `points_reattested`). Keep the existing JSON
fields.

**5. `crates/server/src/main.rs` — the hourly task's log line.**

Where it logs `a day of reported positions became a track`, also log `replaced`.

**6. `crates/core/examples/owntracks_rehearse.rs` — a dry run on copies of real ledgers.**

The owner wants this change rehearsed on **copies** of the real NAS and Mac ledgers before it is
deployed. Write an example program (examples may use the `tempfile` dev-dependency; nothing new in
`Cargo.toml`):

```
cargo run -p phototools-core --example owntracks_rehearse -- \
    --nas <path to a NAS phototools.db> --mac <path to a Mac db.sqlite3> \
    --offset-minutes 60 [--now <unix seconds>]
```

- It **copies** both files into a fresh temporary directory and opens only the copies. It never
  opens the given paths with write access; if a `-wal` file sits beside a given path, it refuses
  and says to copy the database with `sqlite3 <db> ".backup <copy>"` first.
- It records, for each copy, `PRAGMA integrity_check`, `user_version`, the number of tracks, of
  reported day tracks, of labels with more than one reported track, and of `track_points`, and the
  full set of `(at, lat, lon, ele)` in `track_points`.
- On the NAS copy it runs `owntracks::roll_up_due(now, offset, GRACE_SECONDS)` with `now` defaulting
  to the current time.
- It then syncs the Mac copy against the NAS copy with `sync::run`, through a `TimelineRemote` it
  implements in the example over the NAS copy, whose `delete` calls `library::forget_tracks`
  (the same function the server handler calls).
- It prints a before/after table for both copies and checks: **every `(at, lat, lon, ele)` held
  before is held after, on both copies**; the Mac's and the NAS's point sets are equal after the
  sync; no label has more than one reported track on either copy; integrity is `ok`. It exits
  **non-zero** if any check fails and names the first lost point (date, coordinates).

It is a test tool, not a shipped path; keep it small. Test it on ledgers you build yourself (two
temp ledgers, a few days, some split). **You will not have the owner's ledgers: they are their
location history and stay on their machines.** The reviewer runs it on copies of them.

**7. Documents.**

- `docs/owntracks-plan.md`: OT-3's bullet "A fix that arrives after its day was closed produces a
  second, amended track…" now describes the merge; add an `## OT-9` section after OT-8 saying what
  this step does and why (the late last position, the 25 split days, the attribution trap on the
  Mac).
- `docs/timeline-sync-plan.md`: one paragraph saying that a deletion received by sync re-attests
  the surviving tracks' points, and why.
- `CLAUDE.md` gate counts, for the gates whose numbers change.

### Do not touch

- `record_device_fix`, the `/api/timeline/owntracks` endpoint, `read`, `day_start`, `days_due`,
  `GRACE_SECONDS`, `TIMELINE_OFFSET_MINUTES` handling. How positions **arrive** does not change.
- The migrations list in `ledger.rs`: **no new migration, no schema change.** The NAS ledger is at
  `user_version` 12 and must stay there.
- `Ledger::delete_track`'s behaviour when a person deletes a track by hand (desktop
  `commands.rs::delete_track`, server `api.rs` around line 1103). Only the sync and roll-up paths
  re-attest.
- `sync::plan` and its rules; `receive`; the geotag join (`join.rs`); the Timeline UI.
- Anything outside geotag and the two server lines named above.

### Acceptance

- [ ] New tests in `owntracks.rs`, at least these, named as sentences:
  1. a late fix joins its day's track instead of making a second one: one reported track for the
     day afterwards, holding every earlier point plus the late one, all attributed to it; the old
     id is tombstoned.
  2. rolling up the same late fix twice leaves one track with the same id.
  3. a day already split into three tracks becomes one on the next `roll_up_due`, with nothing
     staged, and the point set is unchanged.
  4. a day with one reported track and nothing staged is left alone (same id, no tombstone).
  5. a point a hand-imported track contributed first stays attributed to it, and is still held
     after the merge.
  6. where two reported tracks disagree about an instant, the earlier-imported one's position is
     the one kept.
  7. a merge whose result has the id of an existing track does not delete that track.
  8. a track with creator `OwnTracks` imported from a file is never merged or deleted, even when
     named `OwnTracks <date>`.
  9. a day where one reported track has no stored text is left alone, and its staged fixes stay.
- [ ] New tests in `library.rs` for `forget_tracks`: deleting a track re-attests the instants a
      surviving overlapping track's text holds; instants another track still holds are not touched;
      a non-overlapping track is not touched.
- [ ] New tests in `sync.rs`, using the existing in-memory remote:
  10. **a merged day arriving with its tombstones keeps every position on the receiving side**: the
      local side holds the day as two tracks; the remote holds the merged track and tombstones for
      both; after `run`, the local point set equals the remote's and the day is one track.
  11. the same, when the merged track was pulled by an earlier run and the tombstones arrive in a
      later one.

  **Show that test 10 fails on `main`'s behaviour** (run it once against the unchanged `delete_here`
  path, before step 3) and paste that failure in the report: it is the evidence that the trap is
  real and that the test catches it.
- [ ] `owntracks_rehearse` runs on two ledgers you build, exits 0, and exits non-zero when you
      deliberately delete a point from the NAS copy's result (show both outputs).
- [ ] Test counts: `cargo test -p phototools-core` 546 → 546 + the tests you added, and
      `cargo test --workspace` 1283 → 1283 + the same, every existing test still passing and
      unchanged. List the added test names.
- [ ] No migration added; `git diff main -- crates/core/src/ledger.rs` shows no change inside
      `MIGRATIONS`.

The reviewer will also run `owntracks_rehearse` on copies of the owner's ledgers. The expected
outcome there is: NAS 124 tracks → 98, reported day tracks 120 → 94, split labels 25 → 0,
`track_points` 14013 → 14013 with an identical point set; Mac 123 tracks → 98, `track_points`
14007 → 14013, equal to the NAS's.

### Gates

```sh
cargo fmt --all --check                                   # clean
cargo clippy --workspace --all-targets -- -D warnings     # clean
cargo build --workspace                                   # clean
cargo test -p phototools-core                             # 546 + new, 0 failed — G2
cargo test --workspace                                    # 1283 + new, 0 failed (6 ignored)
cargo test -p phototools-desktop                          # 26
cargo run -p phototools-core --example owntracks_rehearse -- --nas <yours> --mac <yours> --offset-minutes 60
```

### Report back

In **Report** below: what you did; anything that deviates from this brief, and why; the **actual
output** of every gate (counts and failures, never just "passed"); the failing run of test 10 on
the old behaviour; both `owntracks_rehearse` outputs; and anything you could not verify, said
plainly. Do not tick the acceptance boxes above; the review does that.

---

## Report

*Written by the implementer.*

---

## Review

*Written by the architect, after re-running the gates on the branch.*
