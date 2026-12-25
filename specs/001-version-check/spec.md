# Feature Specification: Version check

**Feature Branch**: `001-version-check` (a name only; the maintainer creates branches)

**Created**: 2026-12-25

**Status**: Accepted

**Input**: User description: "A version check for the kafkade apps. Every day, and right after each kafkade-core release, it finds the exact Rust and Swift package versions each active app uses, compares them with known security advisories and with kafkade-core's own list of affected versions, and tells me which apps are still affected until none is left. It must also work for packages installed from GitHub, which normal scanners miss. It includes a rehearsal: a pretend security release with a harmless test package and no public advisory, which must reach every active app the same day."

Only part of this is built; see [tasks.md](tasks.md). A requirement that rests on a decision names it, such as (D1).

Words used here:

- **Active app**: brega, fond, kento, kora, ldgr, rook or toku.
- **Own list**: kafkade-core's public list of its own affected and fixed versions.
- **Outside advisory**: a published security warning about someone else's package.
- **Affected**: the app uses a version that the own list or an outside advisory covers.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See which apps need a kafkade-core fix (Priority: P1)

The maintainer releases a security fix. Soon after, one private report names every active
app still on an affected version, and the version to move to. As each app is updated, it
leaves the report. The alert closes only when no app is left.

**Why this priority**: Until the crates are on crates.io, this is the only warning an app
gets about a kafkade-core package. No app may use a release before it exists.

**Independent Test**: Use made-up app records and a made-up own list, with some apps
affected, some fixed and some not using the package. Compare the report with the known
answer, then "update" the apps one at a time.

**Acceptance Scenarios**:

1. **Given** three apps on an affected version installed from GitHub and no public
   advisory, **When** the fixed version is released, **Then** the report names those three
   apps, the package, the version each uses and the fixed version.
2. **Given** that report, **When** one app's main branch moves to the fixed version and the
   check runs again, **Then** the report names only the other two and the alert stays open.
3. **Given** one affected app left, **When** it is updated and a complete run confirms it,
   **Then** the alert closes and records when.
4. **Given** an app that uses only the Swift package, **When** an affected Swift version is
   listed, **Then** that app is reported just as a Rust one would be.
5. **Given** an app whose own settings ignore an advisory, **When** the own list covers a
   kafkade-core version it uses, **Then** it is still reported as affected.

---

### User Story 2 - Trust that quiet means safe (Priority: P1)

The maintainer sees no alert and can rely on it. If the check couldn't read an app, reach an
advisory source or run at all, it says so. It never treats "I don't know" as "safe".

**Why this priority**: A check that fails quietly is worse than none, because people stop
looking.

**Independent Test**: Break one input at a time (an app, a record, a source, the own list,
the schedule) and confirm that none gives an all-clear.

**Acceptance Scenarios**:

1. **Given** one app that can't be read, **When** the check runs, **Then** the other six are
   still reported, that app is "unknown", and there is no all-clear.
2. **Given** an app with an open finding, **When** a later run can't read it, **Then** the
   finding stays open.
3. **Given** an app that uses an outside Swift package but has no saved record of the exact
   version, **When** the check runs, **Then** Swift is "unknown" for that app.
4. **Given** that no run has completed for 36 hours, **When** that limit passes, **Then** the
   maintainer is told without having to look.

---

### User Story 3 - Prove it with a rehearsal (Priority: P1)

The maintainer publishes a clearly marked pretend security release holding only a harmless
test package. No public advisory exists. The check finds every active app on the old
version, and all seven have the fix ready the same day.

**Why this priority**: It is a Phase 0 exit criterion. It proves the whole route before real
data depends on it.

**Independent Test**: Run the rehearsal and compare its record with SC-006.

**Acceptance Scenarios**:

1. **Given** all seven apps set up with the old test version in Rust and in Swift, **When**
   the pretend fix is released, **Then** the report names all seven, marked as a rehearsal.
2. **Given** that report, **When** the maintainer updates each app, **Then** each leaves the
   report once its exact fixed version is confirmed and its own checks pass.
3. **Given** the last app is confirmed, **When** the rehearsal ends, **Then** a record shows
   the release time and each app's finish time, all on the same day.
4. **Given** a finished rehearsal, **When** the apps are inspected, **Then** no main branch
   and no build contains the test package.

---

### User Story 4 - Daily warning about outside packages (Priority: P2)

Every day the maintainer learns if a published advisory covers any Rust or Swift package an
app uses, wherever it was installed from. Advisories an app has chosen to ignore are listed
separately with the reason, so they are neither forgotten nor noisy.

**Why this priority**: Some apps' own checks already cover part of this for crates.io.
This adds one view for all apps, packages from GitHub, and Swift.

**Independent Test**: Use a made-up app record holding a package with a real published
advisory, once from crates.io and once from GitHub. Both must be reported.

**Acceptance Scenarios**:

1. **Given** the same vulnerable crate version from crates.io in one app and from a GitHub
   tag in another, **When** the check runs, **Then** both apps are reported.
2. **Given** an advisory an app ignores with a reason, **When** the check runs, **Then** it
   appears under "ignored by the app" with that reason and raises no alert.
3. **Given** an advisory with no fixed version yet, **When** the check runs, **Then** it
   appears as "no fix available" and stays until a fix is used or it is ignored.
4. **Given** nothing changed since yesterday, **When** the check runs, **Then** no new alert
   is sent.

### Edge Cases

- **A version number that lies.** A package from a branch or another commit can carry a
  released version number. If the commit isn't the release's own, it is "unknown".
- **A local or patched copy** of a kafkade-core package has no release behind it: "unknown".
- **Two versions of one package in one app.** Each is checked. One affected copy is enough.
- **Rust and Swift on different kafkade-core versions.** Reported as a mismatch, because the
  [conventions](../../docs/conventions.md#using-a-release-in-an-app) require the same one.
- **The fix is itself affected later.** Apps already cleared are reported again.
- **A fork with the same name as a vulnerable package.** Reported as "possible match", since
  it may or may not contain the fix.
- **A tool, test or dormant client pulls in the package.** Still reported, marked as not
  shipped only when that is certain.
- **An advisory is withdrawn or corrected.** The next run follows the source.
- **A new app starts, or an app moves a lock file.** A missing expected file is "unknown". A
  new lock file nobody listed is pointed out.
- **A release happens during a run.** The release gets its own complete run afterwards.
- **A release contains no security fix.** The check still runs and raises no false alert.

## Requirements *(mandatory)*

### Functional Requirements

#### When it runs

- **FR-001**: The check MUST run at least once every day without anyone starting it.
- **FR-002**: The check MUST run after every kafkade-core release and report within 15
  minutes of the release being published (D2).
- **FR-003**: The maintainer MUST be able to start it by hand at any time, for all apps or
  one. A one-app run MUST NOT close findings for other apps.
- **FR-004**: The maintainer MUST be told if no complete run has happened for 36 hours. That
  warning MUST NOT depend on the run that failed to happen.

#### What it reads

- **FR-005**: The check MUST cover all seven active apps, from one list that the maintainer
  controls. An app MUST NOT drop out because it can't be read. pildora is left out while its
  work is paused (D4).
- **FR-006**: For each app it MUST read the exact resolved Rust and Swift versions on the
  main branch as published on GitHub, not a version range or an unpushed local copy (D5).
- **FR-007**: It MUST read every committed Rust lock file and every Swift package record, and
  say which files it read.
- **FR-008**: It MUST identify each package's name, version and origin: crates.io, GitHub with
  tag and commit, or a local copy.
- **FR-009**: An app that declares an outside Swift package without a committed record of the
  exact version MUST be "unknown" for Swift. An app with no outside Swift package MUST be
  shown as "none used", not as checked and safe.

#### How it compares

- **FR-010**: It MUST match packages by identity and version whatever their origin, so that
  a GitHub install is checked as strictly as a crates.io one.
- **FR-011**: It MUST compare kafkade-core packages with the own list, and all packages with
  at least one maintained public advisory source for Rust and one for Swift.
- **FR-012**: For a kafkade-core package from GitHub, it MUST confirm that the recorded commit
  is that release's commit. If not, the result is "unknown".
- **FR-013**: App-level ignore settings MUST NOT hide a match from the own list.
- **FR-014**: Outside advisories an app ignores MUST be listed separately with the app's
  reason, or "no reason given". They don't raise an alert or block the all-clear.
- **FR-015**: Each finding MUST say whether the package is known to ship in the app, known
  not to, or not known. A package known not to ship is still listed.

#### The own list

- **FR-016**: kafkade-core MUST publish a list that programs can read, giving for each
  security problem: an identifier, the packages, the affected versions, the fixed version,
  and a public link once there is one.
- **FR-017**: The list MUST NOT name any app, and MUST NOT describe a problem before its fix
  is public. The entry and the fix are merged together, and the release tag follows right after
  ([P3](plan.md#p3-when-a-problem-joins-the-public-list)).
- **FR-018**: Every release MUST state either which entries it fixes or that it fixes no
  security problem. A release that states neither makes the result incomplete.
- **FR-019**: It MUST be possible to correct the list without a new release, for example when
  an older version turns out to be affected. Corrections go through normal review.
- **FR-020**: A missing, damaged or contradictory list MUST make the result incomplete. The
  plan defines the list's layout, with examples that must be accepted and refused.

#### What it reports

- **FR-021**: One report MUST show, for each app: affected, unknown or clear; and for each
  finding the package, the version used, the fixed version if any, and where it was found.
- **FR-022**: An alert MUST reach the maintainer when a finding is new or changes. An
  unchanged finding MUST NOT alert again each day, but stays in the report.
- **FR-023**: A finding MUST stay open until a complete reading of that app shows it is gone.
- **FR-024**: The all-clear MUST be given only when every app was read, every source answered
  and nothing is affected or unknown. Possible matches, advisories with no fix and packages that
  don't ship all count, unless the app ignores them under FR-014. Notices
  that aren't vulnerabilities, such as "unmaintained", are listed but don't count or alert
  ([P2](plan.md#p2-whether-unmaintained-counts-as-a-problem)). It MUST show when that was.
- **FR-025**: The report MUST say that "clear" describes the main branch, and not what is
  installed on anyone's phone.

#### Privacy

- **FR-026**: The report, the logs and any other output that names an app with a finding or
  an unknown result MUST be visible only to the maintainer (D1).
- **FR-027**: Nothing public MUST show or hint at a result: no log, badge, pass or fail mark,
  issue, comment, branch or pull request made by the check.
- **FR-028**: The check MUST have read-only access to the apps and MUST NOT change them.
- **FR-029**: Requests to advisory sources MUST NOT say which app they are for.
- **FR-030**: No public repository may hold a key that can read the private results.

#### The rehearsal

- **FR-031**: The rehearsal MUST use the normal release, own-list, check and report route, and
  no public advisory. Only the content is pretend.
- **FR-032**: The test package MUST do nothing: no file, network, key or user-data access, and
  no dependencies. It MUST exist for both Rust and Swift.
- **FR-033**: The pretend releases and the list entry MUST be clearly marked as a rehearsal
  wherever they appear, so nobody takes them for a real problem.
- **FR-034**: All seven apps MUST first be seen on the old version, then on the fixed one, in
  both Rust and Swift, with each app's own checks passing (D6).
- **FR-035**: The test package MUST NOT reach any app's main branch or any build given to
  people. Its branches are never merged, and can be deleted once the rehearsal is recorded (D6).
- **FR-036**: A private record MUST keep the release time, each app's finish time and any
  problem. A public note may say only that the rehearsal passed, and when.
- **FR-037**: A rehearsal that misses an app or the day MUST count as failed and be repeated.
- **FR-038**: While a rehearsal runs, real findings MUST still be reported, kept apart from
  rehearsal ones.

### Key Entities

- **App entry**: an active app, where it lives, and which version records to expect. Private.
- **Package in use**: name, version, origin and commit, for one app and one record.
- **Own-list entry**: a kafkade-core security problem with affected and fixed versions. Public
  once the fix is released, and never names an app.
- **Finding**: an app, a package in use and the entry or advisory that covers it. It is
  affected, a possible match, ignored by the app, or resolved.
- **Run**: when and why it ran, what it read, what failed, and whether it was complete.
- **Rehearsal record**: the pretend release and when each app got its fix.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a prepared set of apps with known answers, every affected app is found in
  Rust and Swift, from crates.io and from GitHub, with none missed.
- **SC-002**: After a release, the maintainer has the names of every affected app within 15
  minutes, with no public advisory in existence.
- **SC-003**: In every failure test (an app, record, source or list that can't be read), the
  result is "unknown" or "incomplete". None gives an all-clear.
- **SC-004**: Over 14 days in a row, a complete run happens every day, or the maintainer is
  told within 36 hours of the last complete one.
- **SC-005**: Someone signed out of GitHub who looks through every public repository, log and
  page finds nothing made by the check that shows or hints at an app's result.
- **SC-006**: In the rehearsal, all seven apps have the fix ready, with their own checks
  passing, by the end of the calendar day of the release, in the maintainer's time zone.
- **SC-007**: On a day when nothing changed, the maintainer gets no alerts.
- **SC-008**: From the report alone, the maintainer can tell which apps to update, and to which
  version, in under one minute.

## Assumptions

- The maintainer is the only reader. No one else needs access.
- "Same day" means the fix is **ready to merge**, the target in the
  [design](../../docs/design.md#getting-security-fixes-out-fast). Merging, building and App
  Store review come after.
- Apps follow the [conventions](../../docs/conventions.md#using-a-release-in-an-app): release
  tags only, and committed version records.
- Rehearsal releases are real, permanent tags, because release tags here can't be moved or
  deleted. They use up low version numbers before `v0.1.0`.
- The maintainer makes the releases, commits, merges and account changes. Agents don't.

This depends on:

- **A committed Swift record in each app.** XcodeGen puts it inside the generated Xcode project,
  and all seven apps tell Git to ignore that folder. Each app needs a way to commit it before it
  uses KafkadeKit. The rehearsal is the first time this is needed.
- **Rust and Swift releasing from one tag**, a separate Phase 0 item. The rehearsal needs it.
- **App rules that accept the test package.** This repository is AGPL-3.0, and the licence rules in
  kora and rook refuse AGPL packages today. Their rehearsal branches need a temporary exception,
  or the two apps must be relicensed first.
- **Permission to change the apps for the rehearsal.** This spec doesn't grant it.

## Traceability *(mandatory)*

- **Release requirements**: None; there are no requirement IDs yet. This serves
  [Phase 0](../../docs/roadmap.md#phase-0-set-up-and-agree-the-format), "Build the version check
  before any app uses a release", and its exit criterion that the rehearsal reached every active
  app the same day.
- **Issue**: None yet
- **Related ADRs**: None. Background:
  [getting security fixes out fast](../../docs/design.md#getting-security-fixes-out-fast) and
  [what security checks miss](../../docs/conventions.md#security-checks-cant-see-github-installs)

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-25 against each app's main branch on GitHub.

| Surface | Current behavior | Source |
| --- | --- | --- |
| kafkade-core | No package, release, own list or version check exists | This repository |
| Rust versions | Each active app has one main `Cargo.lock`. One app has a second, for an example | App repositories |
| Rust from GitHub | No active app uses any yet | The lock files |
| Swift packages | No active app uses an outside one. All use only local packages | `project.yml` and `Package.swift` files |
| Swift version records | None is committed. The generated Xcode project, where the record goes, is ignored by Git in all seven apps | `git check-ignore` in each app |
| Existing advisory checks | They vary by app in tool, timing and scope. None gives one view of all apps | App workflows |
| Packages from GitHub | `cargo deny` passed a vulnerable crate from a GitHub tag and failed the same one from crates.io | [Conventions](../../docs/conventions.md#security-checks-cant-see-github-installs) |
| Public Swift advisories | [OSV](https://osv.dev), a public advisory database, returned known advisories for a Swift package looked up by its address | One query for `swift-nio` |
| Scheduled GitHub jobs | They can be late or dropped. In public repositories they stop after 60 days without activity | [GitHub](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: No app data, and the
  [vault format](../../docs/vault-format.md) is unchanged. New: the public own list, and private
  run history and findings. If the private history is lost, a new run rebuilds the current
  findings; only their dates are lost.
- **Encryption, keys, and secrets**: The apps and the own list are public, so reading them needs
  no secret. Any key used to write the report or send alerts stays in the private place, with
  the least access that works, and never appears in logs.
- **Interruption and recovery**: A run that stops partway is incomplete. It closes nothing and
  gives no all-clear. Running it again is always safe.
- **Privacy**: Results are private. No user data is involved, and tests use made-up apps.
  **A limit to be honest about:** the apps' lock files are public, so anyone can compare them
  with public advisories. Keeping results private avoids pointing at a vulnerable app. It
  doesn't hide the versions. The real protection is updating quickly.

## Out of scope

- Updating, committing to, merging or releasing any app (D3).
- Fixing findings the check turns up, or changing the apps' existing advisory checks.
- JavaScript packages, build tools and GitHub Actions.
- Knowing which version is installed on a person's phone, or contacting any app.
- Writing or publishing the public advisory for a real problem.
- pildora while it is paused (D4), and unrelated repositories.
- Checking released builds, until the later step in D5.

## Decisions

### D1: Where the check runs and reports

This is the main choice. The apps and this repository are public, and so are the logs of any
job that runs in them.

- **Options**:
  - **A: a private GitHub repository.** GitHub runs it daily, and the report is a private issue
    there. It works while the Mac is off, and GitHub sends the alerts. It uses a little of the
    account's included run time, and GitHub sometimes delays or skips a scheduled run, so
    FR-004 matters.
  - **B: the maintainer's Mac.** Nothing leaves the Mac and it costs nothing. But it doesn't run
    while the Mac is asleep, off or away, which is when a missed warning matters most.
  - **C: this public repository, naming nothing.** Everyone can see the check exists. But the
    logs are public, and even a pass or fail mark says "some app is vulnerable". One careless
    log line would name it. The names would still need a private place.
- **Recommendation**: **A**, in the existing private `kafkade/github-infra`, so there is no new
  repository to look after. The same check can also be started on the Mac if GitHub is down.
  The own list stays public here, because it names no app. The list of apps and the check itself
  live in the private repository, which also keeps app names out of shared code.
- **Cost**: outsiders can't inspect the check. It serves only the maintainer, so that is
  acceptable. The design says "this repository's own check" and would need a small edit.
- **Status**: Decided by the maintainer on 2026-12-25: **A. In `kafkade/github-infra`, reporting as a private issue**

### D2: How a release starts the check

- **Options**:
  - **A: the maintainer's private release command starts it** once the release is published. No
    key is stored in public. A release made another way waits for the daily run or a manual
    start.
  - **B: the private side looks for new releases every few minutes.** Nothing to remember, but it
    runs hundreds of times for each release, and GitHub may delay it past 15 minutes.
  - **C: this public repository sends a signal.** Immediate, but a public repository would hold a
    key to the private one, which FR-030 forbids.
- **Recommendation**: **A**, with the daily run as the safety net. The maintainer makes every
  release anyway.
- **Status**: Decided by the maintainer on 2026-12-25: **A. The private release command, with daily runs as backup**

### D3: Whether the script that updates an app belongs here

The design has a second tool: one local command that moves an app to the fixed version and runs
its checks.

- **Options**:
  - **A: a later spec.** This check stays read-only and simple. The maintainer updates seven apps
    by hand in the rehearsal, which is slower.
  - **B: include it now.** The rehearsal is easier and closer to the final routine. But a tool that
    changes seven apps has different risks, and the check would wait for it.
- **Recommendation**: **A**. The rehearsal then shows how long updating by hand takes, and what
  the script must handle. Write that spec before Phase 1's first real use. If the rehearsal
  misses the day because updating is slow, write it before repeating the rehearsal.
- **Status**: Decided by the maintainer on 2026-12-25: **A. Not in this spec; a later one**

### D4: Whether pildora is checked while its work is paused

- **Options**:
  - **A: leave it out until work resumes.** The all-clear stays meaningful. Its old packages go
    unwatched.
  - **B: show it separately.** Listed as paused, with no alerts and no effect on the all-clear or
    the rehearsal. A little more to build and read.
  - **C: treat it like the others.** Nothing is missed, but old findings nobody plans to fix could
    block the all-clear for good.
- **Recommendation**: **A**. It isn't shipped, holds no real data and won't use kafkade-core until
  it resumes. Adding it to the list is part of resuming.
- **Status**: Decided by the maintainer on 2026-12-25: **A. Not checked while paused**

### D5: Whether "uses" means the main branch or the last released build

An app can be fixed on its main branch while people still run an older build.

- **Options**:
  - **A: the main branch only.** Simple, and shows what needs fixing. It doesn't show whether a
    fixed build has gone out.
  - **B: the main branch and the last released build.** The full picture. But existing release tags
    come from earlier versions of the apps, so today it would mostly report old, irrelevant
    findings.
- **Recommendation**: **A** now, with the report saying so (FR-025). Add **B** before the first
  build that holds real data, as part of Phase 4.
- **Status**: Decided by the maintainer on 2026-12-25: **A. The main branch for now, and released builds later**

### D6: How the rehearsal reaches the apps

- **Options**:
  - **A: a temporary branch in each app, never merged.** The check reads those branches during the
    rehearsal only. The app's own checks run on them, and main is never touched. It proves
    "ready to merge", not the merge itself.
  - **B: the main branch of each app.** The most realistic. But it takes about three pull requests
    in each of seven apps to add, update and remove a package that does nothing, and brings the
    AGPL licence question forward.
  - **C: copies made only for the rehearsal.** The least work, but it never reaches the apps, so it
    wouldn't meet the Phase 0 exit criterion.
- **Recommendation**: **A**. It meets the same-day target without putting test code in an app. The
  branches are public, but they only name a harmless package marked as a rehearsal. The daily
  run separately proves that the check reads main.
- **Status**: Decided by the maintainer on 2026-12-25: **A. A branch in each app that can be deleted later**

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | Spec | Accepted by the maintainer, with D1 to D6 as recorded above. Planning and implementation aren't authorized by this |
| 2026-12-25 | Change to the spec | FR-017 and FR-024 adjusted to match P2 and P3, accepted by the maintainer with the plan |
