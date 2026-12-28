# Contract: the shared checks

The four checks every app passes for the [Phase 1](../../../docs/roadmap.md#phase-1-storage-and-keys) exit (spec D4).
This list goes into the crate's README, which is the lasting copy (FR-022).

| Check | What the app does | Passes when |
| --- | --- | --- |
| **C1** Nothing readable at rest | Runs each of its journeys with a marker in every piece of content, then scans the library's folder, its caches and its temporary folder, in its Rust tests with `scan`, or on its container with `kafkade-scan` | The report passes |
| **C2** No secret in files or text | Scans the same folders with its made-up keys as secrets, and checks every error, debug output and log line its tests capture with `secrecy::check` | Both pass |
| **C3** Interruptions leave the library | Runs creating, opening, migrating and one save as `Interruption`s, with named points around each commit it can place, `tick()` in SQLite's progress handler on each connection it holds, `expect_points`, `expect_ticks` where it holds the connection, a `witness` on a database that existed before, and a check that opening gives "open", "needs repair" or the expected refusal and that the library's contents are the state before or after. Around `create`, "not found" is correct before the call | Every run passes |
| **C4** Nothing readable after an interruption | The same runs, with the marker and secrets. The scan runs before the check reopens anything | Every run's scan passes |

**How an app shows it passed**: the tests run in the app's CI on every pull request, and the app's spec or Phase 1
issue links the passing run. The testkit doesn't report anywhere; there is no telemetry.

`kafkade-store` runs C1 to C4 on its own create, open, migrate and a save in CI (FR-023): the steps inside `create`,
`open` and the migration runner from its unit tests, and the public calls from its integration tests. The testkit's
`example_app` test runs all four on a made-up app, around the public calls, as an app would (FR-024).

**What the checks can't show**: files SQLite deletes as soon as it makes them, such as its temporary files on Unix,
aren't visible to any scan. Keeping SQLite's temporary storage in memory is a separate matter, outside these checks
([research R6](../research.md#r6-sqlites-temporary-files)).
