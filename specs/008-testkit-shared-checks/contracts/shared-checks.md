# Contract: the shared checks

The four checks every app passes for the [Phase 1](../../../docs/roadmap.md#phase-1-storage-and-keys) exit (spec D4).
This list goes into the crate's README, which is the lasting copy (FR-022).

| Check | What the app does | Passes when |
| --- | --- | --- |
| **C1** Nothing readable at rest | Runs each of its journeys with a marker in every piece of content, then scans the library's folder, its caches and its temporary folder, in its Rust tests with `scan`, or on its container with `kafkade-scan` | The report passes |
| **C2** No secret in files or text | Scans the same folders with its made-up keys as secrets, and checks every error, debug output and log line its tests capture with `secrecy::check` | Both pass |
| **C3** Interruptions leave the library | Runs creating, opening, migrating and one save as `Interruption`s, with named points around each commit and `tick()` in SQLite's progress handler, checking that opening gives "open", "needs repair" or the expected refusal, with a `witness` on the database | Every run passes |
| **C4** Nothing readable after an interruption | The same runs, with the marker and secrets | Every run's scan passes |

**How an app shows it passed**: the tests run in the app's CI on every pull request, and the app's spec or Phase 1
issue links the passing run. The testkit doesn't report anywhere; there is no telemetry.

`kafkade-store` runs C1 to C4 on its own create, open, migrate and a save in CI (FR-023), and the testkit's
`example_app` test runs all four on a made-up app (FR-024).
