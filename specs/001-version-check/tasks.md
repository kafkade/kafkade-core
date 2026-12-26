# Tasks: Version check

**Input**: Design documents from `/specs/001-version-check/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Status**: Accepted. Phases 1 to 5 and the rehearsal, T042 onward, are authorized.

**Tests**: Included, because the plan's verification depends on them. In each story they come first and must
fail before the code is written.

**Organization**: By user story. User Story 4 comes before User Story 3, because the accepted plan makes the
rehearsal the last part.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can be done at the same time as its neighbours, because it touches different files.
- **[Story]**: the user story it serves.
- **Maintainer**: only the maintainer can do it. Agents stop and wait. Every commit, push, branch, tag, pull
  request, account and secret is one of these.

## Path Conventions

- Paths such as `security/affected.json` are in this repository.
- Paths starting with `github-infra/` are in the private repository, checked out beside this one.
- Paths starting with an app's name are in that app's checkout, also beside this one.
- In `github-infra`, tests run with `python3 -m unittest discover -s tools/version_check/tests`.
- **Test data is made up.** Use names such as `exampleA`. A real app's result never goes in this repository.

---

## Phase 1: Setup

**Purpose**: Empty places for the work, with nothing to install.

- [x] T001 [P] Create the Python package in `github-infra/tools/version_check/` (`__init__.py`, `__main__.py`, `tests/__init__.py`) and the launcher `github-infra/tools/version-check`. Standard library only. Exit with a clear message if Python is older than 3.12 (verified: `version-check run` works on Python 3.15; Python 3.9 stops with a message and code 2)
- [x] T002 [P] Create `security/affected.json` as the empty list in [own-list.md](contracts/own-list.md): format 1, no releases, no problems (verified: `npm run check:affected` passed)

---

## Phase 2: Foundational

**Purpose**: The own list, the app list and the shared types. Every story needs them.

- [x] T003 [P] Write one folder for each accept and refuse case in [own-list.md](contracts/own-list.md) under `security/examples/accept/` and `security/examples/refuse/`. Each holds `affected.json` and `tags.txt` (the release tags that exist), so the tag rules can be tested too. The "missing file" case has only `tags.txt` (verified: 4 accept and 25 refuse folders)
- [x] T004 Write `scripts/check-affected.mjs` with no packages: check every example, then `security/affected.json` against the real tags from `git ls-remote --tags origin`. Say which rule failed. Add `check:affected` to `package.json` (verified: `npm run check:affected` passed; a wrong list failed with its rule number)
- [x] T005 Add a job for `npm run check:affected` to `.github/workflows/ci.yml` and to the `needs` list of **CI Pass**. Use only `actions/checkout`, pinned by commit as today. Don't rename the job (verified: actionlint passed; not yet run on GitHub)
- [x] T006 [P] Define package in use, finding, run and outcome in `github-infra/tools/version_check/model.py`, following `data-model.md` for `Finding.Key`, `Finding.Kind`, `Finding.Fixed version` and the run outcomes (verified: unit tests passed)
- [x] T007 [P] Write `github-infra/tools/version_check/apps.toml` with the seven active apps, and its strict loader `github-infra/tools/version_check/apps.py`. Follow `data-model.md` for `App entry.Name, repository`, `App entry.Shipped crate`, `App entry.Expected files` and `App entry.Required check`. Read the real values from each app's main branch (verified: unit tests passed; all seven real apps read)
- [x] T008 [P] Write version comparison in `github-infra/tools/version_check/versions.py` with tests in `github-infra/tools/version_check/tests/test_versions.py`: pre-releases, build details after `+`, and ranges that include the start but not the end (verified: unit tests passed)

**Checkpoint**: `npm run check:affected` and `npm run lint:markdown` pass, and the version tests pass.

---

## Phase 3: User Story 1 - See which apps need a kafkade-core fix (Priority: P1) 🎯 MVP

**Goal**: One command names every app on an affected kafkade-core version, in Rust or Swift.

**Independent Test**: With made-up apps, some affected, some fixed and some not using the package, the report
matches the known answer. Fix them one at a time and each leaves the report.

### Tests for User Story 1

- [x] T009 [P] [US1] Write a helper that builds small made-up Git repositories, with annotated and simple tags, in `github-infra/tools/version_check/tests/fixtures.py` (verified: used by the tests below)
- [x] T010 [P] [US1] Test Rust reading in `github-infra/tools/version_check/tests/test_rust.py`: crates.io, GitHub tag, branch, local copy, two versions of one crate, a second lock file, and what the shipped crate can and can't reach (verified: failed before the code, pass now)
- [x] T011 [P] [US1] Test Swift reading in `github-infra/tools/version_check/tests/test_swift.py`: none used, a correct record, no record, a record that doesn't match the project file, and a package declared in `Package.swift` (verified: failed before the code, pass now)
- [x] T012 [P] [US1] Test the own list in `github-infra/tools/version_check/tests/test_own_list.py` against every folder in `security/examples/` of the kafkade-core checkout. If that folder isn't found, fail; don't skip (verified: failed before the code, pass now against all 29 examples)
- [x] T013 [P] [US1] Test own-list matching in `github-infra/tools/version_check/tests/test_match_own.py`: Rust only, Swift only, both, right and wrong commit, a version mismatch between Rust and Swift, an app's ignore setting that must hide nothing, and an all-fixed set (verified: failed before the code, pass now)

### Implementation for User Story 1

- [x] T014 [US1] Read a repository's main branch in `github-infra/tools/version_check/source.py`: shallow clone, no checkout, list and read files, record the commit, and list release tags with the commits they point to. Never run anything from it (verified: seven real apps read in about 3 seconds)
- [x] T015 [P] [US1] Read `Cargo.lock` in `github-infra/tools/version_check/rust.py`: name, version, origin, tag, commit, and "may ship" or "doesn't ship" from the links in the file (verified: unit tests passed)
- [x] T016 [P] [US1] Read Swift records in `github-infra/tools/version_check/swift.py`: `Package.resolved` versions 2 and 3, and outside packages declared in `project.yml`, `Package.swift` or a committed Xcode project. If a declaration can't be understood, the result is unknown (verified: unit tests passed; real apps show "none used")
- [x] T017 [P] [US1] Read the own list in `github-infra/tools/version_check/own_list.py`, refusing everything the contract says to refuse (verified: unit tests passed)
- [x] T018 [US1] Match packages with the own list in `github-infra/tools/version_check/match.py`, including the commit check and the Rust and Swift mismatch (verified: unit tests passed)
- [x] T019 [US1] Write the report text in `github-infra/tools/version_check/report.py` as in [commands-and-report.md](contracts/commands-and-report.md), with tests in `github-infra/tools/version_check/tests/test_report.py`. Escape everything read from outside, so it can't mention people or link to an app's issue (verified: unit tests passed)
- [x] T020 [US1] Add `version-check run [--app <name>]` and the three exit codes in `github-infra/tools/version_check/cli.py`. Until User Story 4 is done, it says outside advisories weren't checked and never says "clear" (verified: unit tests passed; the real run gave code 2 and never said clear)

**Checkpoint**: The tests pass. `version-check run` lists all seven real apps, the commit read for each, and
"none used" for outside Swift packages. Nothing is written anywhere.

---

## Phase 4: User Story 2 - Trust that quiet means safe (Priority: P1)

**Goal**: It runs by itself, keeps one private issue up to date, and never gives a false all-clear.

**Independent Test**: Break each input in turn. None gives an all-clear. Stop the schedule, and an email comes.

### Tests for User Story 2

- [x] T021 [P] [US2] Test failures in `github-infra/tools/version_check/tests/test_failures.py`: an unreadable app, a missing expected file, a missing shipped crate, a bad own list and a stopped run. The other apps are still reported, and the outcome is incomplete (verified: failed before the code, pass now, for eight kinds of broken input)
- [x] T022 [P] [US2] Test memory between runs in `github-infra/tools/version_check/tests/test_state.py`: new, unchanged, changed, resolved and returning findings; one not rechecked because its app couldn't be read; a one-app run; and damaged memory (verified: failed before the code, pass now)

### Implementation for User Story 2

- [x] T023 [US2] Compare a run with the last one in `github-infra/tools/version_check/state.py`, following `data-model.md` for `Finding.First seen, last seen` and the life of a finding. Alert and all-clear rules come from the kinds table there (verified: unit tests passed)
- [x] T024 [US2] Update the issue in `github-infra/tools/version_check/issue.py`: find or create it, rewrite it only at the end of a run, keep the hidden memory, comment only on a change, close and reopen. Refuse to write to any repository that isn't private. Shorten long reports as the contract says (verified: unit tests with a made-up GitHub passed; ran on GitHub on 2026-12-25)
- [x] T025 [US2] Signal the monitor in `github-infra/tools/version_check/monitor.py` only after a complete run of all apps whose report was saved. Send no content, and never print the address (verified: unit tests passed; signals when everything it covers so far was read, see the plan's Revisions)
- [x] T026 [US2] Write the job in `github-infra/.github/workflows/version-check.yml`: two runs a day about 12 hours apart and not on the hour, a manual start with reason, app and release, a fixed Linux image, `actions/checkout` pinned by commit, permission only to read code and write issues, a time limit, and one run at a time without cancelling the one in progress (verified: actionlint accepts all but the newer `queue` setting, which GitHub documents and accepted; ran on GitHub on 2026-12-25)
- [x] T027 [US2] Add `version-check start [--app <name>] [--release v<version>]` in `github-infra/tools/version_check/cli.py`. It starts the job, finds its own run by a unique label, waits, and gives the outcome and link. If GitHub dropped or replaced the run while it waited its turn, start it again (verified: unit tests with a made-up GitHub passed)
- [x] T028 [US2] Call `version-check start --release` in `github-infra/tools/rust-release.sh` after a tag is pushed, only in kafkade-core. If it fails, say so and print the command to run by hand. Test with a temporary repository and a fake `version-check` (verified: tested with temporary repositories and a stand-in command)
- [x] T029 [P] [US2] Add `version-check` to `github-infra/tools/install.sh` and explain it in `github-infra/tools/README.md` (verified: install tested in a temporary folder)
- [x] T030 [US2] **Maintainer**: create the Healthchecks.io account and a check with a 24-hour period and 12 hours of grace, and save its address as the secret `VERSION_CHECK_MONITOR_URL` used by `github-infra/.github/workflows/version-check.yml` (verified: the job's log says the monitor was told, 2026-12-25)
- [x] T031 [US2] **Maintainer**: review, commit and merge the kafkade-core and `github-infra/tools/version_check/` work so far. The job can't run before this (verified: merged on 2026-12-25)
- [x] T032 [US2] Do steps 1 to 3 and 5 of section 3 in `specs/001-version-check/quickstart.md`. The maintainer confirms that the email arrived. If a mention from the job doesn't send one, stop and propose a plan revision (verified on 2026-12-25: four runs of 14 to 23 seconds; repeats added no comment; a release that doesn't exist gave \"incomplete\" and no signal; signed-out requests got \"not found\". the maintainer confirmed the email for being assigned to the issue. an email for a mention also arrived, on the first run with public advisories)
- [x] T033 [US2] **Maintainer**: pause the job's schedule in GitHub for 36 hours, confirm the monitor's email, and turn it back on (section 3, step 4 of `specs/001-version-check/quickstart.md`) (verified on 2026-12-25 by a shorter test, which the maintainer accepted instead: with the period and grace time at 1 minute, the monitor emailed \"down\" after the signals stopped)

**Checkpoint**: The job runs twice a day (every 3 hours from 2026-12-26). It can't say "clear" yet, because outside advisories aren't checked.

---

## Phase 5: User Story 4 - Daily warning about outside packages (Priority: P2)

**Goal**: The same report also covers published advisories for every Rust and Swift package.

**Independent Test**: One vulnerable crate version, from crates.io in one made-up app and from GitHub in another.
Both are reported.

### Tests for User Story 4

- [x] T034 [P] [US4] Test advisory matching in `github-infra/tools/version_check/tests/test_advisories.py` with a small made-up OSV file: both origins, Swift addresses written in different ways, withdrawn entries, several ranges, several names for one advisory, no fix, unsound, unmaintained and general notices (verified: failed before the code, pass now)
- [x] T035 [P] [US4] Test ignore settings in `github-infra/tools/version_check/tests/test_ignores.py`: `deny.toml` in both of its styles, `.cargo/audit.toml`, with and without a reason, and an unreadable file (verified: failed before the code, pass now)

### Implementation for User Story 4

- [x] T036 [P] [US4] Download and read OSV's full crates.io and Swift lists in `github-infra/tools/version_check/advisories.py`. The run is incomplete if a list is damaged, is more than 10% smaller than last time, or doesn't find its known advisory (`smallvec` 1.6.0 for Rust, an old `swift-nio` for Swift) (verified: unit tests passed; the real lists were read)
- [x] T037 [P] [US4] Read each app's ignore settings in `github-infra/tools/version_check/ignores.py`. If a file can't be read, ignore nothing and say so (verified: unit tests passed)
- [x] T038 [US4] Add outside matches to `github-infra/tools/version_check/match.py` and `github-infra/tools/version_check/report.py`, using `data-model.md` for `Finding.Kind` and `Finding.Source`. A GitHub package sharing a vulnerable crate's name is a "possible match" (verified: unit tests passed)
- [x] T039 [US4] Let `github-infra/tools/version_check/cli.py` say "clear" once every source is read, and extend `github-infra/tools/version_check/tests/test_failures.py` with each advisory failure (verified: unit tests passed, with five advisory failures and a shrinking list)
- [x] T040 [US4] Run `github-infra/tools/version-check run` on the real apps, and compare the Rust result for each with `cargo deny check advisories` or `cargo audit` run by hand. Explain every difference to the maintainer in private. Nothing goes in this repository (verified: the Rust advisories matched `cargo audit` 0.23.0 exactly; `cargo audit` also lists withdrawn crate versions, which this check doesn't cover)
- [x] T041 [US4] **Maintainer**: review, commit and merge `github-infra/tools/version_check/`. The 14 days for SC-004 start with the next scheduled run (verified: merged on 2026-12-25; the first run on GitHub gave the same results as a run on the Mac)

**Checkpoint**: The daily report is complete and can be trusted. Decide what to do about anything it finds as
separate work in each app.

---

## Phase 6: User Story 3 - Prove it with a rehearsal (Priority: P1)

**Goal**: A pretend fix is ready in all seven apps on the day it is released.

**Independent Test**: The private record shows all seven ready on the release's calendar day.

**⚠️ Gate**: This phase makes two permanent releases and changes seven apps on temporary branches. It needs the
maintainer's separate go-ahead, after Phases 4 and 5.

### Build the rehearsal

- [x] T042 [P] [US3] Test the rehearsal in `github-infra/tools/version_check/tests/test_rehearsal.py`: each step for an app, an app never seen on the old version, Rust updated but not Swift, a failing or unfinished check, a finish after midnight, and a real finding at the same time (verified: failed before the code, pass now)
- [x] T043 [US3] Follow the rehearsal in `github-infra/tools/version_check/rehearsal.py`, using the steps in `data-model.md` and each app's `App entry.Required check`. Read the branch `rehearsal/version-check`. Use the time the required check finished, in the maintainer's time zone (verified: unit tests passed; not yet run on GitHub)
- [x] T044 [US3] Add `version-check rehearse --from <tag> --to <tag>` in `github-infra/tools/version_check/cli.py` and its inputs in `github-infra/.github/workflows/version-check.yml`, with its own **Rehearsal** issue. When a release fixes a problem marked `rehearsal`, the normal release start reads the rehearsal branches too, so the real route is what gets tested. It must work before the new tag exists (verified: unit tests passed; not yet run on GitHub)
- [x] T045 [P] [US3] Create the Rust test package: `Cargo.toml` at version 0.0.0, `Cargo.lock`, `rust-toolchain.toml` and `crates/kafkade-rehearsal/`. One constant and one test, no dependencies, AGPL-3.0-only, and an edition that every app's Rust version accepts (verified: formatting, Clippy and the test passed on Rust 1.100.1; also builds on 1.91, the oldest version an app supports)
- [x] T046 [P] [US3] Create the Swift test package: `Package.swift` for `KafkadeKit` (iOS 17, macOS 14), `swift/Sources/KafkadeRehearsal/` and `swift/Tests/KafkadeRehearsalTests/`. One constant and one test, no dependencies (verified: `swift test` passed)
- [x] T047 [US3] Add Rust and Swift jobs to `.github/workflows/ci.yml` with the commands in section 1 of `specs/001-version-check/quickstart.md`, and include both in **CI Pass** (verified: actionlint passed; not yet run on GitHub)
- [x] T048 [US3] **Maintainer**: review, commit and merge the test package, `.github/workflows/ci.yml` and `github-infra/tools/version_check/` (verified: merged on 2026-12-26; every check, including the new Rust and Swift jobs, passed on the pull request)

### The day before

- [x] T049 [US3] Prepare `v0.0.1`: `CHANGELOG.md` entry marked as a rehearsal, version bump, and `security/affected.json` with 0.0.1 fixing nothing (verified: `rust-release.sh prepare patch` passed its checks; `npm run check:affected` passed, and the private reader accepts the list before and after the tag)
- [x] T050 [US3] **Maintainer**: merge that, then push the tag `v0.0.1` with `github-infra/tools/release.sh tag --push`. Confirm that the check started by itself (verified: tagged on 2026-12-26; the release command started the version check by itself)
- [x] T051 [US3] **Maintainer**: create the branch `rehearsal/version-check` from an up-to-date main in all seven app checkouts, such as `rook/`. In rook, first put the uncommitted spec work somewhere safe (verified: all seven apps on `rehearsal/version-check` from an up-to-date main on 2026-12-26)
- [x] T052 [P] [US3] On brega's branch, add both test packages at 0.0.1: `brega/Cargo.toml`, `brega/crates/brega-uniffi/Cargo.toml`, `brega/Cargo.lock`, `brega/apps/brega/project.yml` and its `Package.resolved` (verified: `cargo check -p brega-uniffi` and `cargo deny check` passed; Swift resolved to the release's commit)
- [x] T053 [P] [US3] On fond's branch, do the same in `fond/Cargo.toml`, `fond/crates/fond-ffi/Cargo.toml`, `fond/Cargo.lock`, `fond/apple/FondApp/project.yml` and its `Package.resolved` (verified: `cargo check -p fond-ffi` passed; Swift resolved to the release's commit)
- [x] T054 [P] [US3] On kento's branch, do the same in `kento/Cargo.toml`, `kento/crates/kento-uniffi/Cargo.toml`, `kento/Cargo.lock`, `kento/apps/ios/project.yml` and its `Package.resolved` (verified: `cargo check -p kento-uniffi` passed; Swift resolved to the release's commit)
- [x] T055 [P] [US3] On kora's branch, do the same in `kora/Cargo.toml`, `kora/crates/kora-ffi/Cargo.toml`, `kora/Cargo.lock`, `kora/apple/project.yml` and its `Package.resolved`, and add the licence exception for `kafkade-rehearsal` alone in `kora/deny.toml` (verified: `cargo check -p kora-ffi` and `cargo deny check` passed with the exception; Swift resolved to the release's commit)
- [x] T056 [P] [US3] On ldgr's branch, do the same in `ldgr/Cargo.toml`, `ldgr/crates/ldgr-ffi/Cargo.toml`, `ldgr/Cargo.lock`, `ldgr/apps/ios/project.yml` and its `Package.resolved` (verified: `cargo check -p ldgr-ffi` passed; Swift resolved to the release's commit)
- [x] T057 [P] [US3] On rook's branch, do the same in `rook/Cargo.toml`, `rook/crates/rook-ffi/Cargo.toml`, `rook/Cargo.lock`, `rook/apple/project.yml` and its `Package.resolved`, and add the licence exception for `kafkade-rehearsal` alone in `rook/deny.toml` (verified: `cargo check -p rook-ffi`, `cargo deny check` and rook's script tests passed; Swift resolved to the release's commit. rook's repository check refuses committed files in `apple/Rook.xcodeproj/`, so the branch also allows that one Swift record in `scripts/ci-policy.py`)
- [x] T058 [P] [US3] On toku's branch, do the same in `toku/Cargo.toml`, `toku/crates/toku-ffi/Cargo.toml`, `toku/Cargo.lock`, `toku/toku-apple/project.yml` and its `Package.resolved` (verified: `cargo check -p toku-ffi` and `cargo deny check advisories` passed; Swift resolved to the release's commit)
- [x] T059 [US3] **Maintainer**: in each app, commit (with `git add -f` for `Package.resolved`), push, and run `gh pr create --draft` with a title that starts "Rehearsal". **Don't use `github-infra/tools/pr-submit.sh`**: it turns on automatic merging (verified: seven draft pull requests opened on 2026-12-26, each with only the listed files)
- [x] T060 [US3] Run `github-infra/tools/version-check rehearse --from v0.0.1 --to v0.0.2`. All seven must show "old version seen" and pass their own check. Fix problems now. Don't start the day until this passes (verified on 2026-12-26: all seven show \"old version seen\" in Rust and Swift, and their own required checks passed. CI took 30 to 102 minutes per app, all done within 1 hour 43 minutes of the push. kora's dependency boundary check needed a rehearsal-only exception, in `scripts/check-boundaries.py`)
- [x] T061 [US3] Prepare `v0.0.2`: `CHANGELOG.md` entry marked as a rehearsal, version bump, and `KC-2026-001` in `security/affected.json` exactly as in [own-list.md](contracts/own-list.md). If the year has changed, use the new year in the identifier (verified: `rust-release.sh prepare patch` passed its checks; `npm run check:affected` passed, and the private reader pairs 0.0.2 with the rehearsal from v0.0.1)

### The day

- [x] T062 [US3] **Maintainer**: in the morning, merge that and push the tag `v0.0.2` with `github-infra/tools/release.sh tag --push`. Within 15 minutes the Rehearsal issue must name all seven apps (verified: tagged at 10:40 Pacific on 2026-12-26; the alert posted the same minute)
- [x] T063 [US3] Move every app's rehearsal branch to 0.0.2 for Rust and Swift: the same files as the day before, such as `kora/Cargo.toml` and `kora/apple/project.yml`, with refreshed lock files. The maintainer commits and pushes each (verified: all seven moved by 10:46 and pushed by 10:47; Rust and Swift pointed to the commit `v0.0.2` tags)
- [x] T064 [US3] Run `github-infra/tools/version-check rehearse --from v0.0.1 --to v0.0.2` until all seven are ready, before midnight. If an app or the day is missed, it failed: say so, find out why, and plan a repeat with new version numbers (verified: PASSED on 2026-12-26. Released 10:40, all seven ready by 11:33 Pacific, 53 minutes, each with its own required check passing)

### Afterwards

- [x] T065 [US3] Copy the final record into the private Rehearsal issue through `github-infra/tools/version_check/rehearsal.py`: release time, each app's finish time and every problem. Include how long updating by hand took, for the later update-script spec (verified: the timeline, the 5 minutes of updating by hand, and every finding are in the private record)
- [x] T066 [US3] **Maintainer**: close the seven draft pull requests unmerged, delete the `rehearsal/version-check` branches, and restore rook's work. Then search every app's main branch, such as `rook/Cargo.lock`, and confirm the test package isn't there (verified on 2026-12-26: all seven pull requests closed unmerged, branches deleted on GitHub and locally, and no app's main branch mentions the test package)
- [x] T067 [US3] Remove `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `crates/`, `Package.swift`, `swift/` and their jobs in `.github/workflows/ci.yml`. Keep the own list, its job and both tags (verified: removed with both CI jobs; `npm run check:affected`, `npm run lint:markdown` and actionlint pass; the tags keep the package)

**Checkpoint**: The Phase 0 exit criterion for the rehearsal is met, with a private record to show it.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [x] T068 [P] Explain in `docs/conventions.md` how to commit `Package.resolved` with `git add -f`, where the version check runs, and that every release needs an entry in `security/affected.json` (verified: `docs/conventions.md` explains `git add -f`, where the check runs, and the entry each release needs)
- [x] T069 [P] Update `AGENTS.md` where it says there is no code and lists the checks, and add the own list to `README.md` (verified: `AGENTS.md` and `README.md` updated; `npm run lint:markdown` passes)
- [x] T070 Review the finished job against FR-026 to FR-030: its permissions, its one secret, its logs, and what a signed-out visitor sees of `github-infra/.github/workflows/version-check.yml` (verified: on 2026-12-26: read code and write issues only, one secret, no app name in the log, signed-out requests all return "not found")
- [ ] T071 After 14 days, check the run history and the monitor's log for SC-004, and record the result in `specs/001-version-check/plan.md`

## Phase 8: Verification and documentation

- [x] TV01 Fill the Verification table in `specs/001-version-check/plan.md` with each command, result and evidence. Give no app's results (verified: every row filled; FR-001 and SC-004 wait for T071, and FR-035 for T066)
- [x] TV02 Add the version check to the `Unreleased` section of `CHANGELOG.md` (verified: `CHANGELOG.md` has the version check under Added and the removed packages under Removed)
- [x] TV03 Update Phase 0 in `docs/roadmap.md` only as far as the evidence supports. The public note says only that the rehearsal passed, and when (verified: Phase 0 says only that the rehearsal passed, and when)

---

## Dependencies & Execution Order

```text
Setup ─▶ Foundational ─▶ US1 ─▶ US2 ─▶ US4 ─▶ gate ─▶ US3 (rehearsal) ─▶ Polish
```

- **US1** needs only Phase 2. It is useful alone, from the Mac.
- **US2** needs US1's report. Its 36-hour monitor test can run while US4 is being built.
- **US4** needs US1's readers. Its code doesn't need the daily job, so it can be built beside US2; it changes
  `cli.py`, `match.py` and `report.py`, so finish US2's edits to `cli.py` first.
- **US3** needs all of the above, and the maintainer's go-ahead.
- **The 14-day record** doesn't hold up the rehearsal. It does hold up the last verification entry.
- **No app uses a real kafkade-core release** until US3 has passed.

### Parallel Opportunities

- Setup: both tasks.
- Foundational: the examples, types, app list and version comparison.
- US1: all five test tasks, then the Rust, Swift and own-list readers.
- US2: both test tasks. US4: both test tasks, then the advisory and ignore readers.
- US3: the two test packages, and the seven app branches, which are in separate repositories.

### Parallel Example: User Story 1

```text
Together: test_rust.py, test_swift.py, test_own_list.py, test_match_own.py
Then together: rust.py, swift.py, own_list.py
Then in order: match.py, report.py, cli.py
```

## Implementation Strategy

1. **MVP**: Phases 1 to 3. The maintainer can run it on the Mac and see any app on an affected
   kafkade-core version.
2. **Make it automatic**: Phase 4, so silence can be trusted.
3. **Widen it**: Phase 5, so it covers everyone else's packages too.
4. **Prove it**: Phase 6, over two days the maintainer chooses.

Stop at each checkpoint for the maintainer's review.

## Completion rules

- Tick a task only after its check passes, and note the evidence on its line. Never put an app's result there.
- If the work contradicts the plan, stop and propose a revision for the plan's "Revisions" section.
- Work only on tasks in this list. If something else is needed, stop and say so.
- Agents leave every change uncommitted, in this repository, `github-infra` and the apps.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | Tasks | Accepted by the maintainer |
| 2026-12-25 | Implementation | Phases 1 to 3 (T001 to T020) authorized by the maintainer. Phases 4 onward and the rehearsal aren't |
| 2026-12-25 | Implementation | Phase 4 (T021 to T033) authorized by the maintainer |
| 2026-12-25 | Implementation | Phase 5 (T034 to T041) authorized by the maintainer |
| 2026-12-25 | Implementation | T042 to T047, building the rehearsal without publishing anything, authorized by the maintainer |
| 2026-12-26 | Implementation | T049 to T060, the rehearsal's setup including the `v0.0.1` release and the app branches, authorized by the maintainer |
| 2026-12-26 | Implementation | The timed day, T061 onward, authorized by the maintainer: "I would like to finish this phase as soon as possible" |
