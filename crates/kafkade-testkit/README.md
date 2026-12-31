# kafkade-testkit

Shared checks for the kafkade apps' tests: a plaintext scanner, interruption checks, a secrecy check for text, and a
helper for the shared vector files. Specified in [spec 008](../../specs/008-testkit-shared-checks/spec.md).

**For tests only.** An app adds it under `[dev-dependencies]`, from the same release tag as its other `kafkade-*`
crates, as the [conventions](../../docs/conventions.md#using-a-release-in-an-app) show. It never ships in an app.

```toml
[dev-dependencies]
kafkade-testkit = { git = "https://github.com/kafkade/kafkade-core", tag = "vX.Y.Z", version = "X.Y.Z" }
```

All data it is given must be made up. Never point it at a real library, key or feed.

## Shared checks

Every app passes these four for the [Phase 1](../../docs/roadmap.md#phase-1-storage-and-keys) exit, in its own
tests, the same way ([contract](../../specs/008-testkit-shared-checks/contracts/shared-checks.md)).
[`tests/example_app.rs`](tests/example_app.rs) runs all four on a made-up app.

| Check | What the app does | Passes when |
| --- | --- | --- |
| **C1** Nothing readable at rest | Runs each journey with a marker in every piece of content, then scans the library's folder, its caches and its temporary folder: with `scan::Scan` in its Rust tests, or with `kafkade-scan` on its container | The report passes |
| **C2** No secret in files or text | Scans the same folders with its made-up keys as secrets, and checks every error, debug output and log line its tests capture with `secrecy::check` | Both pass |
| **C3** Interruptions leave the library | Runs creating, opening, migrating and one save as `interrupt::Interruption`s: named points around each commit it can place, `interrupt::tick()` from SQLite's progress handler on each connection it holds, `expect_points`, `expect_ticks` where it holds the connection, a `witness` on a database that existed before, and a check that opening gives "open", "needs repair" or the expected refusal with the state before or after. Around `create`, "not found" is correct until the library is linked into place, which happens only after its migrations, inside the call | Every run passes |
| **C4** Nothing readable after an interruption | The same runs, with the marker and secrets; the scan runs before the check reopens anything | Every run's scan passes |

**How an app shows it passed**: these tests run in the app's CI on every pull request, and the app's spec or Phase 1
issue links a passing run. The testkit reports nowhere: no telemetry.

**What points and ticks reach**: only code that calls them. An app ticks on connections it holds, and stops around
`kafkade-store`'s calls; the steps inside `create`, including the migrations it runs before the library appears,
`open` and the migration runner are stopped at by `kafkade-store`'s own unit tests. An app whose own create step
migrates in the same call installs its progress handler before that call, not after. SQLite counts a handler's
instructions per statement, so a handler set to fire every N instructions never fires for a short statement: in
tests, fire it on every instruction.

**Point names** use letters, digits, spaces, `-`, `_` and `.`, at most 80 characters; use `.` to separate parts, as
in `app.before-commit`.

**Secrets and names**: the scan looks for each secret in every encoding it knows, so a value that also appears in file
names, such as a library id in a folder's name, can't be a secret: every file under that folder would match. Check
such names exactly instead, and keep the scan's secrets to keys and other values that never appear in a name.

**What the checks can't show**: files deleted as soon as they are made, such as SQLite's temporary files on Unix,
aren't visible to any scan. SQLCipher doesn't encrypt temporary files, so keeping SQLite's temporary storage in memory
matters, and is outside these checks
([research R6](../../specs/008-testkit-shared-checks/research.md#r6-sqlites-temporary-files)). `kafkade-store` keeps
it in memory on every connection it opens, from 0.2.2
([spec 009](../../specs/009-store-temp-memory/spec.md)); a connection an app opens to its library itself must run
`PRAGMA temp_store = MEMORY` too. A stopped process
isn't a loss of power: the system keeps what it wrote.

## Using it

```rust
use kafkade_testkit::interrupt::{self, Interruption};
use kafkade_testkit::scan::Scan;
use kafkade_testkit::this_test;

#[test]
fn saving_survives_every_stop() {
    Interruption::new()
        .setup(|dir| { /* make the library */ })
        .operation(|dir| { /* open it, tick, save, with points around the commit */ })
        .check(|dir, _stop| Ok(()))
        .marker("EXAMPLEMARKER01")
        .secret(&[7; 32])
        .witness("library.db")
        .expect_points(&["before the commit", "after the commit"])
        .run(&this_test!());
}
```

A key the run itself makes, such as a library's random key, isn't known before the run: `secrets_from` works it out
from each run's folder in the parent, just before that run's scan, such as by unlocking the run's key header with the
made-up password.

A test that needs a second process, such as one holding a library open, uses `kafkade_testkit::child`: the parent's
`Child::start` re-runs one of the test binary's own tests with a role and a folder, that test holds what its role says
and calls `child::ready()` and `child::wait_until_done()`, and dropping the parent's `Child` ends it, also when the test
fails. `Child::kill` stops it as a crash would.

One interruption check per test function. A failure names the stop and the command that repeats it:
`KAFKADE_TESTKIT_STOP='<test name>@tick:<k>'`. `KAFKADE_TESTKIT_RUNS` sets the number of seeded runs, 32 by
default, and `KAFKADE_TESTKIT_SEED` another seed.

The command, for an app's container after its Swift tests:

```bash
cargo install --locked --git https://github.com/kafkade/kafkade-core --tag vX.Y.Z kafkade-testkit --bin kafkade-scan
kafkade-scan --markers markers.txt --secrets secrets.txt "$(xcrun simctl get_app_container booted <bundle id> data)"
```

It exits 0 when the scan passed, 1 with findings or failures, and 2 for bad input
([contract](../../specs/008-testkit-shared-checks/contracts/cli.md)).
