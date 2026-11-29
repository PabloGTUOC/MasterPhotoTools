# Working in this repository

This file is for implementing agents. [`CLAUDE.md`](CLAUDE.md) is the authority on the project;
read it before starting work, because its rules apply to every agent, not only to Claude.

## How work reaches you

You are the **implementer**. Work arrives as a **brief** in [`docs/briefs/`](docs/briefs/), one file
per step (`DV-17.md`), written from [`TEMPLATE.md`](docs/briefs/TEMPLATE.md).

- Do what the brief's **Change** section says, and nothing it does not. Ideas for more go in your
  report, not the code (G11).
- Work on a branch named for the brief (`dv-17`), cut from `main` after the brief is committed.
  **Never commit to `main`** and never merge your own branch: it reaches `main` only after the
  review says **Approved**.
- When you finish, fill in the brief's **Report** section: what you did, what deviated and why, the
  **actual output** of every gate (counts, not "passed"), and anything you could not verify.

## Rules that are easiest to break

The full list is G1–G11 in `CLAUDE.md`. These are the ones a change made under pressure tends to break:

- **G7 — never weaken a test to make it pass.** No changed assertion, loosened budget, `#[ignore]`,
  or deleted test. Fix the code, or report the failure.
- **G1 — no logic in a binary crate.** `crates/server`, `crates/desktop`, `crates/rollchrome-desktop`
  and `crates/rollchrome-cli` hold transport and lifecycle only; functionality goes in a `core` crate.
- **G10 — no `todo!()`, `unimplemented!()`, bare `unwrap()` or swallowed error** on a shipped path.
- **G8 — no new dependency** unless the brief allows it and the reason is recorded.
- **G9 — do not edit `SPECIFICATION.md`.**

## Gates

The exact commands and the expected counts are in `CLAUDE.md` under **Gates**, and each brief lists
the ones it needs. Run them all before reporting. The toolchain is pinned in `rust-toolchain.toml`.
