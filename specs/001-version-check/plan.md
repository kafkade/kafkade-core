# Implementation Plan: Version check

**Branch**: `001-version-check` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-version-check/spec.md`

**Status**: Accepted. Parts 1 to 3 are built, up to task T041. The rehearsal and the 14-day record remain.

## Summary

A small private program reads the exact Rust and Swift versions from each app's main branch, compares them
with a public advisory database and with kafkade-core's own list, and keeps one private issue up to date. It
runs every 3 hours on GitHub and after every release. An outside monitor warns if it stops.

The work has four parts, each useful alone:

| Part | Where | Result |
| --- | --- | --- |
| 1. The own list and its checks | kafkade-core (public) | A list that programs can read, with good and bad examples |
| 2. The check | github-infra (private) | `version-check run` works on the Mac |
| 3. The daily job, report, monitor and release hook | github-infra (private) | It runs by itself and says when it can't |
| 4. The rehearsal | All repositories | A pretend fix reaches seven apps in a day |

## Technical Context

**Language/Version**: Python 3.12 or later for the check. JavaScript on the repository's pinned Node for
checking the own list. Rust and Swift only for the test package.

**Primary Dependencies**: None beyond Python's standard library, Git and the GitHub command-line tool. The
job uses one GitHub action, `actions/checkout`, pinned by commit.

**Storage**: One JSON file in this repository; findings inside a private issue

**Testing**: Python's `unittest` with made-up apps; `cargo test` and `swift test` for the test package

**Target Platform**: GitHub-hosted Linux, and the maintainer's Mac

**Project Type**: Command-line tool with a scheduled job

**Performance Goals**: Report within 15 minutes of a release. The trial took about 10 seconds of work.

**Constraints**: Read-only on the apps; nothing public about results; no app code is ever run

**Scale/Scope**: Seven apps, about 3,400 locked Rust packages, about 3,400 advisories

Nothing is left to clarify. The evidence is in [research.md](research.md).

## Constitution Check

*Checked before research and again after design. The gate passes, with the points below.*

| Principle | Result |
| --- | --- |
| Share mechanisms, keep policy in the app; no app names in shared code | Pass. The app list and the check are private. The own list may not name an app |
| Code earns its place | Exception: the test package protects no data. See Complexity Tracking |
| Rust decides, Swift carries; no bindings | Pass. The two halves of the test package don't touch each other |
| No invented cryptography, no telemetry, no secrets in logs | Pass. No cryptography. The monitor's address is a stored secret |
| Saved or synced formats need approval first | Pass. No app format changes. The own list's layout is a [contract](contracts/own-list.md) approved with this plan |
| Nothing public about an unfixed weakness | Pass. Results are private. These documents give no app's results |
| Rust and Swift checks arrive with the first code, inside **CI Pass** | Planned. The job's name doesn't change |
| Agents don't commit, tag, or open pull requests | Pass. Every such step is the maintainer's |
| A spec is not a release | Pass. The two rehearsal tags are the maintainer's, and authorized separately |

## Project Structure

### Documentation (this feature)

```text
specs/001-version-check/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── own-list.md
│   └── commands-and-report.md
└── checklists/requirements.md
```

### Source Code

```text
kafkade-core/ (public)
├── security/
│   ├── affected.json              the own list
│   └── examples/{accept,refuse}/  files every reader must agree on
├── scripts/check-affected.mjs     checks the list and the examples
├── .github/workflows/ci.yml       adds the list, Rust and Swift jobs to CI Pass
│
│   only until the rehearsal is over:
├── Cargo.toml, Cargo.lock, rust-toolchain.toml
├── crates/kafkade-rehearsal/
├── Package.swift
└── swift/{Sources,Tests}/KafkadeRehearsal{,Tests}/

github-infra/ (private)
├── tools/version-check            the command
├── tools/version_check/           reading, matching, reporting, app list, tests
├── tools/{release.sh,rust-release.sh,install.sh,README.md}   small edits
└── .github/workflows/version-check.yml
```

**Structure Decision**: Split by who may see it. The list is public because other users of the packages need
it too. Everything that names an app is private, as D1 decided.

## How it works

1. **Read.** Clone each main branch without checking it out, and read its lock files, Swift records and
   Swift project files. An outside Swift package without a matching record is "unknown".
2. **Trust.** For a kafkade-core package from GitHub, compare its commit with the release tag's.
3. **Match.** Compare everything with OSV's Rust and Swift lists, and kafkade-core packages with the own list.
4. **Sort.** Set aside what the app ignores, and mark what certainly doesn't ship.
5. **Compare with last time.** Alert only on what's new. Close a finding only if its app was read again.
6. **Report.** Update the private issue. Signal the monitor only if everything was read.

## Decisions for the maintainer

These came up while planning. The maintainer chose the recommendation for each.

### P1: Who notices if the check stops

- **A: an outside monitor, [Healthchecks.io](https://healthchecks.io).** Free, and it works when both GitHub
  and the Mac are off. It needs a new account and sees only that a signal arrived, and when.
- **B: a reminder on the Mac.** No new account. But it can't warn while the Mac is off or asleep, so it
  doesn't fully meet FR-004.
- **C: a second GitHub job.** Nothing new, but if GitHub's schedules stop, both stop.
- **Recommendation**: **A**.
- **Status**: Decided by the maintainer on 2026-12-25: **A. An outside monitor, Healthchecks.io**

### P2: Whether "unmaintained" counts as a problem

Some Rust advisories say only that nobody maintains a package. They often have no fix.

- **A: list them, without an alert, and let the all-clear stand.** Real problems stay visible.
- **B: treat them like vulnerabilities.** Stricter, but the all-clear may never come until each app
  ignores them one by one.
- **Recommendation**: **A**. This narrows FR-024. "Unsound" packages, which can
  cause memory errors, still count as real.
- **Status**: Decided by the maintainer on 2026-12-25: **A. List them, without an alert**

### P3: When a problem joins the public list

FR-017 says not before its fix is released. But the list entry, the fix and the tag can't appear at the same
instant.

- **A: put the entry in the same pull request as the fix, and push the tag right after merging.** The entry is
  public for a few minutes before the tag, but no earlier than the fix itself.
- **B: add the entry in a second pull request after the tag.** It follows the letter of FR-017, but adds a step
  during an emergency, and the 15 minutes depend on it.
- **Recommendation**: **A**.
- **Status**: Decided by the maintainer on 2026-12-25: **A. In the same pull request as the fix, with the tag pushed right after**

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| A test package that protects no data | The Phase 0 rehearsal needs something harmless to release | Waiting for real code would let an app use a release before the route is proven. It is removed from main afterwards |
| Two programs read the own list | The public repository must check its list, and the private check must not run public code | One shared program would cross the public and private line. The shared examples keep the two in agreement |

## Architecture decisions

None. This repository has no ADRs; the lasting choices are D1 to D6 in the [spec](spec.md#decisions) and P1 to
P3 above.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: No app data. The own list has a format number, and a reader refuses one it
  doesn't know. If the issue's hidden findings are lost or damaged, the next run rebuilds them and alerts again.
- **Failure and interruption handling**: The issue is changed only at the end of a run, so a stopped run leaves
  the last report in place. One unreadable app doesn't stop the others. Runs wait for each other instead of
  overlapping. Every failure ends as "incomplete".
- **Security boundaries**: The job can read its own repository and write its issues, nothing else. Its token lasts
  only for the run. The one stored secret is the monitor's address. Everything read from the apps, the
  list and OSV is treated as untrusted text: never run, and escaped before it goes in the report.
- **Unchanged guarantees**: The vault format, each app's own checks and settings, release tag protection, and the
  name **CI Pass**.

## Order and gates

1. Parts 1 and 2, then part 3. The maintainer reviews and commits each.
2. The daily job runs for 14 days (SC-004). The rehearsal doesn't need to wait for that.
3. Part 4 needs the maintainer's separate go-ahead, because it makes two permanent releases and changes seven
   apps on temporary branches.
4. No app uses a real kafkade-core release until parts 1 to 4 have passed.

When this is built, update [conventions](../../docs/conventions.md) with how to commit the Swift record, and the
`Unreleased` section of the changelog.

## Verification *(mandatory)*

"Tests" are the automated tests, and "QS" is a section of the [quickstart](quickstart.md).

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | Scheduled runs every 3 hours; run history over 14 days | Blocked: needs T071 | Scheduled every 3 hours since 2026-12-26, twice a day before. GitHub skipped or delayed every slot at first; the first scheduled run started on 2026-12-26, 4 hours 37 minutes late. Covered meanwhile by the monitor and by runs after each release |
| FR-002, SC-002 | QS 4: time from tag to report | Passed | `v0.0.2` tagged at 10:40 Pacific on 2026-12-26; the alert posted the same minute. `v0.0.1` also started the check by itself |
| FR-003 | Tests: one-app run leaves other findings alone; QS 3 step 1 | Passed | Tests `test_one_app_run` and `test_one_app_run_does_not_reopen_a_closed_issue`; `version-check start` run by hand several times |
| FR-004 | QS 3 step 4 | Passed | With the monitor at 1 minute, it emailed "down" after the signals stopped, 2026-12-25. The shorter test was approved in place of 36 hours |
| FR-005 | Tests: unreadable app is unknown, never missing; QS 2 | Passed | Test `test_every_broken_input`: the other app is still reported, and the run is incomplete |
| FR-006, FR-007 | QS 2: commits and files listed; tests: extra and missing files | Passed | The report lists each app's commit and every file read; tests `test_missing_and_extra_files` |
| FR-008, FR-010 | Tests: the same crate from crates.io, GitHub and a local copy | Passed | Tests `test_origins` and `test_same_version_from_crates_io_and_from_github` |
| FR-009 | Tests: Swift with, without and with an outdated record | Passed | Tests in `test_swift.py`: none used, correct, missing and mismatched records |
| FR-011 | Tests and the two known advisories on every run; QS 2 | Passed | Tests in `test_advisories.py`; every run looks up two known advisories. On 2026-12-25 the Rust results matched `cargo audit` 0.23.0 for all seven apps exactly |
| FR-012 | Tests: right commit, wrong commit, branch, local copy | Passed | Test `test_a_version_number_is_not_trusted_without_its_commit`; the rehearsal checked every app's commit against the tag |
| FR-013, FR-014 | Tests: an ignore hides nothing from the own list, and its reason is shown | Passed | Tests `test_an_apps_ignore_setting_hides_nothing`, `test_ignored_by_the_app` and `test_ignores.py` |
| FR-015 | Tests: reachable and unreachable packages | Passed | Tests `test_what_may_ship` and `test_what_may_ship_comes_first` |
| FR-016 to FR-020 | `npm run check:affected`; tests on every shared example | Passed | `npm run check:affected` in CI: 4 lists accepted and 25 refused, each for its own rule. The same examples pass in the private reader's tests. The list changed twice without breaking either reader |
| FR-021, FR-025, SC-008 | Tests on the report text; the maintainer reads it against the clock | Passed | Tests in `test_report.py`. On 2026-12-26 the maintainer updated the two apps the report named on the same day |
| FR-022, SC-007 | Tests; QS 3 step 2 | Passed | Tests in `test_state.py`; repeated runs on 2026-12-25 added no comment |
| FR-023, FR-024, SC-003 | Tests: break each input in turn | Passed | Test `test_every_broken_input` covers 13 broken inputs; none closed the issue, dropped a finding or signalled the monitor |
| FR-026, FR-027, SC-005 | QS 3 step 5 | Passed | Signed out, the issues, workflow file and runs all return "not found"; the job's log names no app, 2026-12-26 |
| FR-028, FR-030 | Review the job's permissions and stored secrets | Passed | The job can read code and write issues only; its one secret is the monitor's address; kafkade-core has no secrets |
| FR-029 | Review: only whole advisory lists are downloaded | Passed | `advisories.py` downloads only the full OSV lists and sends no package or app name; test `test_a_list_without_its_known_advisory_is_refused` |
| FR-031, FR-033 | QS 4: same commands and list as a real release; every label checked | Passed | The rehearsal used `release tag --push`, the list of affected versions and the normal job, with no public advisory. Every release note, list entry and issue says REHEARSAL |
| FR-032 | Review the package; its lock file lists one package | Passed | The package had no dependencies, forbade unsafe code and did nothing; its lock file listed one package |
| FR-034, FR-036, FR-037, SC-006 | QS 4: the rehearsal record | Passed | PASSED on 2026-12-26: released 10:40, all seven apps ready with their own checks by 11:33 Pacific. Private record in the Rehearsal issue |
| FR-035 | QS 4: search every app's main branch afterwards | Passed | On 2026-12-26 the seven drafts were closed unmerged and their branches deleted; no app's main branch mentions `kafkade-rehearsal` or `KafkadeRehearsal` |
| FR-038 | Tests: a real and a rehearsal finding together | Passed | Test `test_a_real_problem_is_reported_at_the_same_time_but_apart`; during the rehearsal the real findings stayed in their own issue |
| SC-001 | Tests: a prepared set with known answers | Passed | The tests' prepared apps with known answers; the comparison with `cargo audit` |
| SC-004 | 14 days of run history and the monitor's log | Blocked: needs T071 | 14 days of runs from 2026-12-26 |

## Revisions

- **Approved by the maintainer on 2026-12-25**: the command also has exit code 64, for wrong use such as an unknown app name, so
  that a typing mistake isn't mistaken for a result. The [contract](contracts/commands-and-report.md) now lists it.
- **Approved by the maintainer on 2026-12-25**: until Phase 5 adds outside advisories, every run is "incomplete", so the monitor would
  never hear from it and couldn't warn if it stopped. For now the job signals when it read everything it covers so far.
  The report still says "incomplete". Once Phase 5 is done, this is the same as the accepted rule.
- **Approved by the maintainer on 2026-12-25**: a short test replaces pausing the job for 36 hours. With the monitor's
  period and grace time at 1 minute, one signal was sent and then none, and the "down" email arrived. This proves that
  the warning reaches the maintainer, but not the exact 36 hours, which rest on the monitor's normal settings of 1 day
  and 12 hours. FR-004 itself doesn't change.
- **Found during the rehearsal's setup, 2026-12-26, not a change to the plan:** rook's repository check refuses any
  committed file inside `apple/Rook.xcodeproj/`, where the Swift record has to live. The rehearsal branch allows that
  one file. Before rook adopts a real release, rook needs the same exception on its main branch, with the maintainer's
  approval in rook. rook's pull request titles must also start with a type such as `chore:`, so the rehearsal pull
  requests use `chore: rehearsal of a security release (do not merge)` rather than starting with "Rehearsal".
- **Also found during setup:** kora's dependency boundary check allows only an approved list of direct dependencies,
  so its rehearsal branch skips the test package there; real adoption needs kora's approval for the shared crates. And
  across the seven apps, 12 jobs need a Mac, while the GitHub plan runs at most 5 Mac jobs at once
  ([GitHub](https://docs.github.com/en/actions/reference/limits)). On the timed day, CI time is set by that queue,
  not by any one app.
- **Approved by the maintainer on 2026-12-26:** the job runs every 3 hours, at 17 minutes past, instead of twice a day.
  GitHub skipped or delayed every scheduled run at first, and the first one came 4 hours 37 minutes late. With 8 slots
  a day, one dropped or late run doesn't break FR-001. Each run takes under a minute.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | Plan | Accepted by the maintainer, with P1 to P3 as recorded above. Implementation and the rehearsal releases aren't authorized by this |
| 2026-12-25 | Change to the plan | Both entries under Revisions, exit code 64 and when to signal the monitor, approved by the maintainer |
| 2026-12-25 | Change to the plan | A short test of the monitor replaces the 36-hour one, approved by the maintainer |
| 2026-12-26 | Change to the plan | The check runs every 3 hours instead of twice a day, approved by the maintainer |
