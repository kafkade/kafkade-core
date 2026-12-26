# Quickstart: proving the version check works

How to check the finished feature. Nothing here works yet. Commands are described in
[contracts/commands-and-report.md](contracts/commands-and-report.md).

## 1. Automated tests

In `github-infra`:

```bash
python3 -m unittest discover -s tools/version_check/tests
```

They use made-up apps and need no network. They must cover: crates.io and GitHub installs, Swift, wrong
commits, local copies, two versions of one package, ignored advisories, every unreadable input, and every
example in kafkade-core's `security/examples/`.

In `kafkade-core`:

```bash
npm run check:affected
npm run lint:markdown
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --locked
swift test
```

## 2. A real run that changes nothing

```bash
version-check run
```

Expect all seven apps, the commit read for each, both advisory lists, and "none used" for outside Swift
packages. The result stays on the Mac.

## 3. The GitHub job

1. `version-check start`. Expect the same findings in the private issue, and an email.
2. Run it again. Expect no new comment and no email.
3. Make one input unreadable in a test run, such as a repository name that doesn't exist. Expect
   "incomplete", no all-clear and no signal to the monitor.
4. Set the monitor's period and grace time to 1 minute, then run `version-check start`. Expect a "down" email a few
   minutes later. Changing the times alone sends nothing. Set them back to 1 day and 12 hours.
5. Signed out of GitHub, look for the job, its logs and the issue. Expect "not found" for each.

## 4. The rehearsal

The day before:

1. Release `v0.0.1` with the test package.
2. In each app, make the branch `rehearsal/version-check`, add the test package for Rust and Swift at 0.0.1,
   and open a **draft** pull request with `gh pr create --draft`. **Don't use `pr-submit`**: it turns on
   automatic merging. In kora and rook, add the licence exception on that branch.
3. `version-check rehearse --from v0.0.1 --to v0.0.2`. Expect "old version seen" for all seven, and every
   app's own check passing. Fix any problem now, not on the day.

On the day, starting in the morning:

1. Release `v0.0.2` with `KC-2026-001` on the own list. Note the time.
2. Expect all seven apps named, marked as a rehearsal, within 15 minutes.
3. Update each branch to 0.0.2 for Rust and Swift, and push.
4. Run the `rehearse` command again until all seven say "ready". Expect that before midnight.

Afterwards:

1. Save the private record. Close the draft pull requests and delete the branches.
2. Remove the test package from kafkade-core's main branch. The two tags and the list entry stay.
3. Confirm that no app's main branch has the test package.
