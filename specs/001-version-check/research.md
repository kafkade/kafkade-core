# Research: Version check

Tested on 2026-12-25 with cargo 1.100.1, Swift 6.4.4, XcodeGen 2.49.1 and Python 3.15.2, in
temporary folders that were then deleted. No app was changed. This file is public, so it gives
no app's results.

## R1. How to read the apps

- **Decision**: Make a shallow Git clone of each app's main branch, without checking files out,
  and read only the version files from it.
- **Rationale**: All seven apps took 7 seconds in total. It needs no key, uses no GitHub request
  allowance, records the exact commit read, and never runs an app's code.
- **Alternatives**: GitHub's API, which needs a key or has a low limit; `cargo metadata`, which
  downloads every package; local checkouts, which may be out of date or have unpublished work.

## R2. Where the outside advisories come from

- **Decision**: Download [OSV](https://osv.dev)'s full lists for crates.io and Swift on each run,
  and match on our side.
- **Rationale**: One source covers both languages, and includes RustSec and GitHub's advisories.
  The two files are about 4 MB. Matching all seven apps took about one second. OSV never learns
  which packages or apps we ask about (FR-029). A match uses name and version only, so a package
  from GitHub is treated like one from crates.io (FR-010).
- **Alternatives**: `cargo deny` and `cargo audit`, which skip packages from GitHub; OSV's online
  query, which sends our package names; OSV-Scanner, another tool to pin whose handling of
  Git installs we would have to prove.
- **Guard**: every run also looks up two known, permanent advisories (`smallvec` 1.6.0 and an old
  `swift-nio`). If either isn't found, or a list is much smaller than last time, the run is
  incomplete. The file dates can't show staleness: the Swift list was ten days old simply because
  nothing had changed.

## R3. Exact versions and commits from GitHub installs

- **Decision**: Trust a kafkade-core version only if the recorded commit equals the commit its
  release tag points to.
- **Rationale**: In a test with an annotated tag, the kind the release tool makes, both `Cargo.lock` and
  `Package.resolved` recorded the underlying commit, not the tag's own identifier. `git ls-remote
  --tags` lists both, so the comparison needs only the entry ending in `^{}`, or the plain entry
  for a simple tag.
- **Alternatives**: The version number alone. A branch can carry a released number.

## R4. How an app can commit its Swift versions

- **Decision**: Add the file once with `git add -f`:
  `<App>.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved`. Leave the rest of the
  generated project ignored.
- **Rationale**: Git keeps tracking a file once added, even in an ignored folder; later edits showed
  up normally. XcodeGen kept the file when it regenerated the project. A build told to use only the
  recorded versions accepted a current file and refused an out-of-date one.
- **Alternatives**: Exceptions in `.gitignore`, which need a chain of about seven lines for each app; a
  copy beside `project.yml`, which can drift from the file Xcode uses.
- **Risk**: Someone could remove the file by accident. The check then reports "unknown", not clear.
- This fills a gap in the [conventions](../../docs/conventions.md#using-a-release-in-an-app), which say to
  commit the file but not how.

## R5. What ships and what doesn't

- **Decision**: Start from the one Rust crate each app builds into its iPhone and Mac app, and follow
  the links in `Cargo.lock`. Anything it can't reach is "doesn't ship". Everything else is "may ship".
- **Rationale**: The lock file includes build-time, test and other-platform links, so this can only
  overcount what ships. "Doesn't ship" is therefore certain, as FR-015 needs. It takes no build tools.
- **Limit**: It never says "ships" for certain. The report says "may ship".
- **Alternatives**: `cargo tree`, which is more exact but downloads every package.

## R6. Language and home

- **Decision**: Python with only its standard library, in `kafkade/github-infra` under `tools/`, run by a
  GitHub-hosted Linux job.
- **Rationale**: Python reads JSON, TOML and ZIP files by itself. With no packages to install, the tool
  that watches for bad dependencies has none. It runs the same on the Mac.
- **Alternatives**: Bash, like the other tools there, which is a poor fit for version comparison; Rust,
  which would need a build on every run.

## R7. Where the report and its memory live

- **Decision**: One private issue, rewritten by each run. A hidden block in it holds the findings in
  machine-readable form, which is the only memory. New or changed findings add a comment that mentions
  and is assigned to the maintainer, which makes GitHub send a notification.
- **Rationale**: The job then needs permission only to read its own code and write issues.
- **Alternatives**: Committing a state file, which gives the job write access to the repository that
  manages all the others; build artifacts, which expire.
- **To confirm while building**: that a mention by the job's own account reaches the maintainer by email.

## R8. Starting it on time

- **Decision**: Two scheduled runs a day, about 12 hours apart and not on the hour, plus a start from the
  release command.
- **Rationale**: GitHub says scheduled runs
  [can be delayed or dropped](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule),
  above all on the hour. Two a day means one lost run doesn't break FR-001 or trip the 36-hour warning.
- **What "published" means**: Cargo and Swift can install a version as soon as its tag is pushed, so the 15
  minutes start then.

- **Later change**: every 3 hours from 2026-12-26, after GitHub delayed or skipped the twice-daily runs. See the
  [plan's Revisions](plan.md#revisions).

## R9. Noticing that the check has stopped

- **Decision**: An outside monitor; see P1 in the [plan](plan.md#decisions-for-the-maintainer).
- **Rationale**: Something that runs on GitHub can't warn that GitHub's schedule stopped.
  [Healthchecks.io](https://healthchecks.io/pricing/) is free for up to 20 jobs, and emails when an
  expected signal doesn't come.

## R10. Unmaintained packages

- **Finding**: OSV's Rust list also has notices that aren't vulnerabilities. In this test 272 entries said
  "unmaintained" and 7 were general notices, out of about 4,600. They often have no fix.
- **Decision**: List them without an alert; see P2 in the plan. "Unsound" entries, which can
  cause memory errors, count as real findings.

## R11. Letting AGPL test code through licence checks

- **Decision**: On the rehearsal branches of kora and rook only, add an exception for the one test crate.
- **Rationale**: In a test, `cargo deny` refused an AGPL crate and accepted it with an exception naming that
  crate. The branch is never merged, so neither app's real rules change.
- **Alternatives**: Relicensing first, which is Phase 1 work; a different licence for the test crate, which
  breaks the settled "AGPL everywhere" rule.

## R12. Running each app's own checks on a branch

- **Decision**: Open a **draft** pull request for each rehearsal branch, and close it unmerged.
- **Rationale**: All seven apps run their checks on pull requests to main. Only some also allow a manual run
  on a branch. A draft can't be merged by accident.
- **Warning**: Don't use the `pr-submit` tool for these. It turns on automatic merging.
