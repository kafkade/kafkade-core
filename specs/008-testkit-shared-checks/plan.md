# Implementation Plan: kafkade-testkit with the plaintext scanner and the shared checks

**Branch**: `008-testkit-shared-checks` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

**Status**: Implemented on 2026-12-27, with Revision 1, and released as `v0.2.1` on 2026-12-28 (GitHub release,
immutable).

## Summary

Add `kafkade-testkit`, a Rust crate that apps and this repository use only in tests. It has four parts:

- **A plaintext scanner.** It searches the folders a test names for markers and made-up keys, in every encoding the spec
  lists, and fails closed: a folder it can't read, or that has nothing in it, never passes. A command, `kafkade-scan`,
  runs the same scanner on an app's container after its Swift tests (spec D1).
- **Interruption checks.** An operation runs again in a child process of the same test, and is killed at each named
  point and at seeded "ticks" from SQLite's progress handler, which repeat exactly (spec D2, research R1).
- **A secrecy check for text.**
- **A vector helper.** `kafkade-crypt`'s vector tests move onto it (spec D3).

`kafkade-store` runs the four shared checks (spec D4) on its own create, open, migrate and a save in CI. An app-shaped
example runs them all with only the shared crates. Nothing in a saved format changes.

## Technical Context

**Language/Version**: Rust, edition 2024, the workspace's `rust-version` 1.91; built locally with the pinned stable
toolchain.

**Primary Dependencies**: `aho-corasick` 1 (and `memchr`) for the search (R4), `serde_json` 1 for vector files (R9) and
`zeroize` 1.9 for secrets. Dev-dependencies: `kafkade-store`, `kafkade-crypt`, `rusqlite` 0.44 with `bundled` and
`hooks`. No `kafkade-*` crate is a normal dependency (R8).

**Storage**: none of its own. It reads the files under test, and makes one folder per interruption run under the
system's temporary folder.

**Testing**: `cargo test`, plain and with `--features sqlcipher-tests`; one `--ignored` test for the 1 GiB scan, run
alone in CI.

**Target Platform**: macOS and Linux for the testkit's own tests. The interruption checks in `kafkade-store` also run in
the **Store on Windows** job, where `Child::kill` uses `TerminateProcess`.

**Project Type**: a library crate with one binary, `kafkade-scan`, in the Rust workspace.

**Performance Goals**: scanning 1 GiB in under a minute on CI (SC-008); an interruption check of 32 seeded runs in
seconds, since each run is one short process.

**Constraints**: test-only (FR-001); no app names (FR-002); nothing copied from scanned files or inputs into any text
(FR-003); read-only on what it scans (FR-004); no unsafe code (the workspace forbids it); no dependency change for
`kafkade-crypt` (FR-005).

**Scale/Scope**: about eight source modules, one binary, and new tests in `kafkade-crypt` and `kafkade-store`.

No question is left open; the research resolved each.

## Constitution Check

Checked against [AGENTS.md](../../AGENTS.md), which the constitution points to.

| Rule | How this plan meets it | Result |
| --- | --- | --- |
| Share mechanisms and formats; keep policy in the app | The crate takes markers, secrets, folders, operations and checks from the test; it knows no app, schema or file layout | Pass |
| Code earns its place: two apps and protects data | Every app needs the shared checks for the Phase 1 exit; kora and fond each built their own scanner | Pass |
| Rust decides, Swift carries | No Swift: Swift-driven journeys are scanned by the Rust command (D1). No bindings | Pass |
| `kafkade-crypt` has no file, network or platform access | It gains a dev-dependency only; `scripts/check-crypt-deps.sh` checks its normal dependencies, which don't change | Pass |
| Don't invent cryptography | None. The seeded runs use a simple non-cryptographic generator to choose ticks, which protects nothing | Pass |
| Never fall back to plaintext, or create, reset or replace a library | The crate checks for exactly this. It never changes what it scans | Pass |
| No telemetry; no secrets in logs or errors | Reports hold numbers and redacted paths only; a test checks every text the crate makes (SC-004) | Pass |
| Saved formats need a spec and approval first | No format changes; the vector file is read, never changed | Pass |
| Test data is made up | Made-up markers, keys and schemas | Pass |
| Checks | The new tests run in the existing **Rust**, **Store on Windows** and **Dependencies** jobs. One step is added to **Rust** for the 1 GiB scan. No new job, so **CI Pass** is unchanged | Pass |
| Git | The maintainer commits and opens every pull request | Pass |

Re-checked after the design below: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/008-testkit-shared-checks/
├── spec.md
├── plan.md                  # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── scanner.md           # the scanner and the secrecy check
│   ├── interruption.md      # interruption checks
│   ├── vectors.md           # the vector helper
│   ├── cli.md               # kafkade-scan
│   └── shared-checks.md     # C1 to C4, for the README
├── checklists/requirements.md
└── tasks.md                 # made by /speckit-tasks after approval
```

### Source code

```text
Cargo.toml                                      # member kafkade-testkit; opt-level 3 for aho-corasick and memchr in dev
crates/kafkade-testkit/
├── Cargo.toml                                  # feature sqlcipher-tests = ["kafkade-store/sqlcipher-tests"]
├── README.md                                   # test-only, how to use it, the shared checks (FR-001, FR-022)
├── src/
│   ├── lib.rs
│   ├── pattern.rs                              # markers, secrets and their forms
│   ├── scan.rs                                 # the scanner and its report
│   ├── redact.rs                               # paths and child output without markers or secrets
│   ├── secrecy.rs                              # the check for text
│   ├── interrupt.rs                            # point, tick, Interruption, this_test!
│   ├── vectors.rs                              # VectorFile, Case, Ops
│   └── bin/kafkade-scan.rs
└── tests/
    ├── scan.rs, fails_closed.rs, secrecy.rs, cli.rs
    ├── interrupt.rs                            # broken on purpose; repeatable stops
    ├── vectors.rs
    ├── large.rs                                # 1 GiB, ignored unless asked
    └── example_app.rs                          # sqlcipher-tests: C1 to C4 on a made-up app
crates/kafkade-crypt/Cargo.toml                 # dev-dependency kafkade-testkit
crates/kafkade-crypt/tests/vectors.rs, src/vector_tests.rs   # through the helper
crates/kafkade-store/Cargo.toml                 # dev-dependency kafkade-testkit; rusqlite "hooks" in dev
crates/kafkade-store/src/files.rs               # its test-only stop points also call interrupt::point (Revision 1)
crates/kafkade-store/src/open.rs, runner.rs     # test-only points at their writes and commits; unit-test checks (Revision 1)
crates/kafkade-store/tests/shared_checks.rs     # C1 to C4; the positive control in both builds
.github/workflows/ci.yml                        # the 1 GiB step in Rust
docs/design.md, docs/conventions.md, README.md, AGENTS.md   # say the testkit exists
CHANGELOG.md                                    # Unreleased: Added
```

**Structure Decision**: A third crate in the existing workspace, at `crates/kafkade-testkit/` as the
[conventions](../../docs/conventions.md#layout) planned. No Swift changes (D1).

## Order of work

1. The crate's skeleton as a workspace member, with every module declared and `Cargo.lock` refreshed, its README saying
   it is for tests only, and `cargo deny` passing with the new dependencies.
2. Verify first: the child re-run and `this_test!()` in a unit test and an integration test (R3); a tick from a progress
   handler stopping at the same place twice (R1); `Child::kill` leaving a hot journal (R2). If any differs from the
   research, stop and propose a revision.
3. Patterns, the scanner and the report, with its tests first: every form, fails closed, redaction (SC-001, SC-003,
   SC-004). Then the secrecy check.
4. `kafkade-scan` and its tests; the 1 GiB test and its CI step (SC-008).
5. Interruption checks, with the broken-on-purpose operation and the repeat test (SC-005, SC-006).
6. The vector helper, then `kafkade-crypt`'s vector tests moved onto it, with every case accounted for (SC-007).
7. `kafkade-store`'s shared checks and the positive control (FR-023); the example app (FR-024, SC-009).
8. Documents and the changelog. The release is the maintainer's: a new crate breaks nothing, so the
   [conventions](../../docs/conventions.md#releases) make it a patch release.

## Planning decisions

The spec's D1 to D4 are settled. These are smaller choices made while planning, each decided as recommended.

### P1: The seed for random runs

- **A (recommended)**: a fixed seed for each test, made from its name. CI runs the same stops every time, so a failure
  is never intermittent. `KAFKADE_TESTKIT_SEED` picks another to look further, and `KAFKADE_TESTKIT_RUNS` asks for more
  runs.
- **B**: a new seed on every run, printed. Covers more over time, but a pull request can fail on a stop unrelated to
  its change.
- **Status**: Decided by the maintainer on 2026-12-27: **A. A fixed seed for each test, made from its name**

### P2: The search library

- **A (recommended)**: `aho-corasick`, by the author of `memchr` and `regex`: one pass for every pattern, with letter case
  ignored where needed (R4). One new crate in the dependency tree.
- **B**: `memchr` only, one pass per pattern, about 30 passes per file. Fewer dependencies; SC-008 would be harder to
  meet.
- **Status**: Decided by the maintainer on 2026-12-27: **A. `aho-corasick`**

### P3: The command's name

- **A (recommended)**: `kafkade-scan`, a binary in `kafkade-testkit`, installed with `cargo install`
  ([contract](contracts/cli.md)). One plain word for what it does, as the [conventions](../../docs/conventions.md#names)
  ask.
- **B**: a separate crate for the command. Its own version and README, but one more crate to release.
- **Status**: Decided by the maintainer on 2026-12-27: **A. `kafkade-scan`, a binary in `kafkade-testkit`**

## Complexity Tracking

No rule is broken, so nothing needs justifying.

## Architecture decisions

- None in this repository. The crate follows the design's `kafkade-testkit` line; the choices above are planning
  decisions.

## Data, security, and recovery design

- **Migrations and compatibility**: Unchanged. No saved format; `vectors/crypt/v0.json` is read through the helper and
  stays byte for byte the same, which the **Vectors** job checks.
- **Failure and interruption handling**:
  - The scanner fails on anything it couldn't read; a scan that read nothing never passes.
  - An interruption run that never reached its stop fails as "not repeatable", and one that never started the test
    fails as "child didn't run the test".
  - Every run uses its own new folder, removed after a pass and kept after a failure, with its path in the report.
  - Killing the testkit's own process leaves only those folders.
- **Security boundaries**:
  - Markers and secrets stay in the test's memory and the child's. They pass to the child only through the test's own
    code, which runs in both, never through arguments or environment variables.
  - Secrets are wiped when dropped. No text the crate makes holds them, and paths are redacted.
  - `kafkade-scan` reads markers and secrets from files only.
  - The crate has no network access, and no telemetry.
- **Not covered**: SQLite's temporary storage. SQLCipher doesn't encrypt temporary files, and on Unix SQLite deletes
  them at once, so no scan can see them (R6). The bundled SQLCipher keeps them in memory by default, but an app can
  change that. A check belongs in `kafkade-store`, outside this spec.
- **Unchanged guarantees**: `kafkade-crypt`'s and `kafkade-store`'s public interfaces and behaviour; `kafkade-crypt`'s
  normal dependencies; the vector file; the Swift package.

## Verification

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo tree --locked -e normal -i kafkade-testkit` lists no crate; README says test-only | Passed | `cargo tree --locked -e normal -i kafkade-testkit` lists no dependent; README says test-only, dev-dependencies only, 2026-12-27 |
| FR-002 | T032: review that `crates/kafkade-testkit/src` has no app names, schemas or screens | Passed | Review of `crates/kafkade-testkit/src`: no app names, schemas or screens; markers, secrets, folders, operations and checks come from the test, 2026-12-27 |
| FR-003 | `tests/secrecy.rs`: every report, error, `Debug` and child output made in the tests, checked for every marker and secret | Passed | `tests/secrecy.rs` (5 tests) passes: reports, errors, `Debug`, redacted paths and interruption failures from a child and a check that print the marker on both streams hold no marker or secret, 2026-12-27 |
| FR-004 | `tests/scan.rs`: a scanned folder's file contents, sizes, modification times and permissions unchanged after a scan | Passed | `tests/scan.rs` `scanning_changes_nothing` passes: contents, sizes, modification times and permissions unchanged, 2026-12-27 |
| FR-005 | `cargo +1.91 check --locked`; `cargo deny check`; `scripts/check-crypt-deps.sh` | Passed | `cargo +1.91 check --locked`, `cargo deny check` (advisories, bans, licenses, sources ok) and `scripts/check-crypt-deps.sh` pass, 2026-12-27 |
| FR-006 | `tests/scan.rs`: each marker form, in contents and in names | Passed | `tests/scan.rs` `each_marker_form_gives_exactly_one_finding` passes, 2026-12-27 |
| FR-007 | `tests/scan.rs`: each secret form, at each base64 alignment | Passed | `tests/scan.rs` `each_secret_form_gives_exactly_one_finding` passes, base64 at each offset, padded and not, both alphabets, 2026-12-27 |
| FR-008 | `tests/fails_closed.rs`: short and non-alphanumeric markers, short secrets refused | Passed | `tests/fails_closed.rs` `weak_markers_and_short_secrets_are_refused` passes, 2026-12-27 |
| FR-009 | `tests/fails_closed.rs`: missing, a link, not a folder, empty or only excluded, unreadable; `cargo test -p kafkade-testkit --lib scan`: changed during a read and between listings | Passed | `tests/fails_closed.rs` (11 tests) and `cargo test -p kafkade-testkit --lib scan` (4 tests: grown, removed, touched, added) pass, 2026-12-27 |
| FR-010 | `tests/fails_closed.rs`: a link to a folder holding a marker isn't followed, and is listed | Passed | `tests/fails_closed.rs` `links_are_never_followed_and_a_linked_root_is_refused` and `excluding_a_link_never_hides_its_target` pass, 2026-12-27 |
| FR-011 | `tests/fails_closed.rs`: an exclusion is listed with its reason; a pattern-like path matches only itself | Passed | `tests/fails_closed.rs` exclusion tests pass: listed with its reason code, matches only itself, bad exclusions refused, 2026-12-27 |
| FR-012 | `tests/scan.rs`: the report's sections and the searched-forms line | Passed | `tests/scan.rs` `the_report_lists_what_was_read_and_found` passes, 2026-12-27 |
| FR-013 | `tests/scan.rs`: a marker and a secret across a piece boundary; `tests/large.rs` | Passed | `tests/scan.rs` `a_pattern_across_two_pieces_is_found` and `tests/large.rs` pass, 2026-12-27 |
| FR-014 | `tests/cli.rs`: `kafkade-scan` on a folder, each exit status | Passed | `tests/cli.rs` (4 tests) passes: exit statuses 0, 1 and 2, markers and secrets from files, exclusions, 2026-12-27 |
| FR-015 | `tests/interrupt.rs`: a child runs the operation and is killed at a point and at a tick | Passed | `tests/interrupt.rs` `every_point_and_seeded_tick_is_stopped_at_and_checked` passes: 3 points, 32 seeded ticks, each `Stop` seen by the check, 2026-12-27 |
| FR-016 | `tests/interrupt.rs`: an operation that leaves the marker unencrypted fails by the scan | Passed | `tests/interrupt.rs` `plaintext_left_on_disk_fails_by_the_scan` and `the_scan_runs_before_the_check_can_clean_up` pass, 2026-12-27 |
| FR-017 | `tests/interrupt.rs`: `KAFKADE_TESTKIT_STOP` repeats the same stop | Passed | `tests/interrupt.rs` `a_stop_named_for_a_test_runs_only_there` and `tests/verify_first.rs` `a_tick_is_the_same_moment_in_every_run` pass, 2026-12-27 |
| FR-018 | `tests/interrupt.rs`: a witness catches a file made again in its place | Passed | `tests/interrupt.rs` `a_witness_catches_a_replaced_file` and `a_witness_catches_a_removed_file` pass, 2026-12-27 |
| FR-019 | `tests/secrecy.rs`: each form in text | Passed | `tests/secrecy.rs` `every_written_form_of_a_secret_is_caught` passes, 2026-12-27 |
| FR-020 | `tests/vectors.rs`: each refusal; an unread field fails by id | Passed | `tests/vectors.rs` (6 tests) passes, 2026-12-27 |
| FR-021 | `cargo test --locked -p kafkade-crypt`; `make.py --check vectors/crypt/v0.json`; `git diff --exit-code vectors/` | Passed | `cargo test -p kafkade-crypt` passes, 23 cases in the unit test and 124 in the integration test; `make.py --check` confirmed 147 of 147; regenerating gave an identical file; `git diff --exit-code vectors/` passes, 2026-12-27 |
| FR-022 | README lists C1 to C4 as [contracts/shared-checks.md](contracts/shared-checks.md) | Passed | `crates/kafkade-testkit/README.md` "Shared checks" lists C1 to C4; `npm run lint:markdown` passes, 2026-12-27 |
| FR-023 | `cargo test --locked -p kafkade-store --features sqlcipher-tests --test shared_checks`, and plain | Passed | `cargo test -p kafkade-store --test shared_checks`: 2 controls plain; with `sqlcipher-tests`, 9 tests; `--lib interrupted`, 4 tests, 2026-12-27. Pull request #37: **Rust** and **Store on Windows** succeeded, 2026-12-28 |
| FR-024 | `cargo test --locked -p kafkade-testkit --features sqlcipher-tests --test example_app` | Passed | `cargo test -p kafkade-testkit --features sqlcipher-tests --test example_app` passes, 4 tests, 2026-12-27 |
| FR-025 | Changelog entry; the release and its `security/affected.json` entry are the maintainer's | Passed | Released as `v0.2.1` (#39), with its `security/affected.json` entry and changelog section, 2026-12-28 |
| SC-001 | `tests/scan.rs`: one finding per placed pattern, none without | Passed | `tests/scan.rs` passes: exactly one finding per placed pattern, none in a clean folder, 2026-12-27 |
| SC-002 | `tests/shared_checks.rs` in `kafkade-store` | Passed | `kafkade-store` `shared_checks`: the plain database, its WAL and its hot journal are found; the encrypted library, its journal, WAL, `-shm` and key check are clean, 2026-12-27 |
| SC-003 | `tests/fails_closed.rs` | Passed | `tests/fails_closed.rs` and the scan unit tests pass; every case fails the scan, 2026-12-27 |
| SC-004 | `tests/secrecy.rs` | Passed | `tests/secrecy.rs` passes, 2026-12-27 |
| SC-005 | `tests/interrupt.rs`; `cargo test --locked -p kafkade-store --features sqlcipher-tests --lib interrupted`; `kafkade-store`'s `shared_checks` | Passed | `tests/interrupt.rs`, `kafkade-store --lib interrupted` and `shared_checks` pass; the migration also with `KAFKADE_TESTKIT_RUNS=300`, 2026-12-27 |
| SC-006 | `tests/interrupt.rs` repeat test | Passed | `a_stop_named_for_a_test_runs_only_there` and `a_tick_is_the_same_moment_in_every_run` pass, 2026-12-27 |
| SC-007 | `kafkade-crypt` tests, and one expected result changed by hand to see the failure name it | Passed | Changing `database_key/protected` by hand failed with that id; the file was put back, 2026-12-27 |
| SC-008 | `cargo test --locked -p kafkade-testkit --test large -- --ignored --show-output`, in the debug build CI uses, time recorded | Passed | `cargo test --locked -p kafkade-testkit --test large -- --ignored --show-output`: 1.00 GiB in 2.4 s locally, debug build, Apple silicon Mac, 2026-12-27; 3.8 s in pull request #37's **Rust** job, 2026-12-28 |
| SC-009 | `example_app` | Passed | `example_app` passes, 4 tests, 2026-12-27 |

## Revisions

### Revision 1: after the analysis and review (2026-12-27)

**Status**: Accepted by the maintainer on 2026-12-27 ("approve revisions"). Made at the maintainer's request ("fix all
findings"), from `/speckit-analyze` and a review by GPT-6.2 Sol. The changes are in the contracts, research, data model,
tasks and this plan; the spec gained one note under D2, one edge-case sentence, one assumption and a clearer FR-009.

1. **Reach of the interruption checks (U1).** Points and ticks stop only code that calls them. `create`'s and `open`'s
   inner steps, and the runner's commits, are reached from `kafkade-store`'s unit tests through new test-only points in
   `src/files.rs`, `src/open.rs` and `src/runner.rs`. Integration tests and the example stop around the public calls,
   and tick inside migrations and saves on the connection they hold. `expect_points` and `expect_ticks` make a run that
   reaches nothing fail.
2. **Order after a stop (I1).** Witness, then scan, then the test's check, so reopening a library can't remove a journal
   before it is scanned. A control case proves it.
3. **Fail-closed scanning (U2).** Emptiness counts files read, so a root whose files are all excluded is empty. A root
   that is a link fails, folder-listing errors fail, and a second listing at the end catches changes between reads. The
   caller keeps the roots still, and FR-009 now says so. FIFOs, sockets and devices may be excluded by exact path. Roots
   are resolved to their real paths first, and an exclusion with a link below its root is refused, so excluding a link
   never hides its target; refusing every linked parent, as the review proposed, would
   refuse every temporary folder on macOS, under `/var`.
4. **Vector routing (C1).** By each case, not by operation: cases with `random`, and the `derive` cases, whose function
   is crate-private, run in `kafkade-crypt`'s unit test (23), the rest in its integration test (124), and each asserts
   its count. Only a case that expects a refusal may leave input fields
   unread.
5. **No text from outside reaches output (S1).** Exclusion reasons are fixed codes. The check runs in a second child and
   returns a fixed code; every line a child prints other than its framed messages is dropped, never stored or shown.
   Paths stay in reports, with any part holding a marker or secret hidden: a finding that doesn't name its file can't be
   acted on, and the testkit runs only on made-up data. Opaque path ids, which the review proposed, were not adopted.
6. **Overlapping matches (U3).** The search uses `aho-corasick`'s overlapping search, and maps each match to every
   pattern and form it belongs to.
7. **Random moments are counted, not timed (I2).** The spec's D2 gains a note.
8. **Temporary files (I3).** The checks cover files left on disk; Windows children get `TMP` and `TEMP` too.
9. **Fixtures that prove something (U4).** The journal fixtures force pages to disk, put the marker in the pages the
   journal saves, keep the WAL from being checkpointed, and assert the files exist before scanning; checks compare the
   library's contents with the state before or after.
10. **Child protocol (U5).** Framed lines on standard error, both pipes drained, a successful exit for `Finished`, a
    stop and wait on timeout, SplitMix64 for seeds, repeated names numbered, and `KAFKADE_TESTKIT_STOP` naming its
    test. Interrupting `create` allows "not found" before the call. A non-repeatable operation is tested by one whose
    replay ends before its stop, since threads can't be detected.
11. **Build and verification (G1 to G3, F1, P1, A1).** `Cargo.lock` is refreshed and every module declared in T001; the
    Verification rows above run what they claim; FR-002 gets a review task; the data model's names match the tasks;
    the timeout is settable and tested.

### Review by a model from another family (2026-12-27)

GPT-6.2 Sol reviewed the spec, plan, contracts and tasks in four rounds, alongside `/speckit-analyze`. Revision 1 holds
every change. Two proposals were adopted only in part, with the reasons in items 3 and 5: refusing every linked parent
folder, and opaque path ids in reports. The last round reported no blocking issues.

### Review of the implementation by a model from a third family (2026-12-27)

Gemini 4 Hydrogen reviewed the staged implementation in two rounds. It found no blocking or important issues. Its two
small findings were fixed, each with a test: `try_run_stop` now checks its inputs as `try_run` does, and
`kafkade-scan --allow-empty` marks every copy of a folder given twice. A second round, asked to look harder at Windows
paths, at whether a child's messages could make a run pass falsely, and at whether the `kafkade-crypt` vector tests
lost any assertion, found nothing.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Decisions | P1 to P3 decided by the maintainer, each as recommended, as recorded above |
| 2026-12-27 | Plan | Accepted by the maintainer, with P1 to P3 as recorded above. Implementation isn't authorized by this |
| 2026-12-27 | Revision 1 | Accepted by the maintainer, with the spec's FR-009, D2 note, edge case and assumption it changed. Implementation isn't authorized by this |
