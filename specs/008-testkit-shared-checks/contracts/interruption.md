# Contract: interruption checks

Module `kafkade_testkit::interrupt`. [Research R1 to R3](../research.md#r1-stops-that-repeat-exactly) explain the
choices.

## In the code under test

| Call | Does, when the process isn't a child of an interruption check | Does, in a child told to stop there |
| --- | --- | --- |
| `point("name")` | Nothing | Sends `stopped` and waits to be killed |
| `tick()` | Nothing | The same, at its numbered call |

Both cost one cached environment check when unused. Names are constants in the code, never data. An app calls `tick()`
from SQLite's progress handler on a connection it holds:

```rust
conn.progress_handler(1, Some(|| { kafkade_testkit::interrupt::tick(); false }))?;
```

**Reach.** Points and ticks stop only code that calls them. A test can tick only on a connection it holds, and can name
points only in code it can change. `kafkade-store`'s `create` and `open` make their own connections, and its migration
runner commits inside, so their inner steps are reached from `kafkade-store`'s own unit tests, through test-only calls
in the crate, as `create` already has. Integration tests and apps stop around those calls, and tick inside a migration
on the connection they pass in.

## In the test

A test builds an `Interruption` and runs it with its own name, from `this_test!()`:

| Part | Runs in | Given |
| --- | --- | --- |
| `setup` | the parent, before each run, in a new empty folder | the folder |
| `operation` | the child | the folder |
| `check` | a second child, after the witness and the scan; returns `Ok` or a fixed code (`&'static str`) | the folder and the `Stop` |
| `markers`, `secrets` | | scanned after every run (FR-016) |
| `extra_roots` | | folders under the run's folder to scan, besides the folder itself |
| `witness` | | a file whose first 16 bytes must be unchanged after every run, if it existed after `setup` (R7) |
| `expect_points` | | the named points the count run must reach, in order |
| `expect_ticks` | | that the count run must reach at least one tick |
| `timeout` | | how long a run may take, 60 seconds unless set |

A child dispatches before anything else in the test: `Interruption::run` checks for the child's environment first, and
runs only `operation`, or only `check` in a check child. `setup` runs only in the parent, and nothing passes between
them except the folder and the `Stop`. Running the check in a child keeps anything it prints or panics with out of the
test's output.

`Stop` is `Point(name)`, `Tick(k)` or `Finished`.

## The runs

1. **Count**: one run without a stop. It records the named points reached, in order, and the number of ticks. It fails
   if the operation fails, the child exits unsuccessfully, a point in `expect_points` is missing or out of order, or
   `expect_ticks` is set and no tick was reached. A run with no point and no tick fails unless the test says that only
   `Finished` applies.
2. **Each named point** that was reached, in order. A name reached twice is stopped at each time, as `name#1`, `name#2`.
3. **Seeded runs**: `KAFKADE_TESTKIT_RUNS` of them, 32 by default, each stopping at a tick drawn from 1 to the count,
   from a seed (SplitMix64, a fixed published algorithm). The seed is fixed for each test, from its name, unless
   `KAFKADE_TESTKIT_SEED` sets another (P1). With no ticks, there are no seeded runs.
4. **Finished**: the count run's folder is also checked, as `Stop::Finished`.

The child's `TMPDIR`, `SQLITE_TMPDIR`, `TMP` and `TEMP` point to a `tmp` folder inside the run's folder, so temporary
files that stay are scanned too, on Unix and Windows ([research R6](../research.md#r6-sqlites-temporary-files)). Files
SQLite deletes as soon as it makes them can't be seen by any scan.

After each run, in this order: the parent waits for the child to end; checks the **witness**; **scans** the roots; and
only then runs the test's **check**, in a second child, which may open the library and so change its files. Nothing
that could recover a journal runs before the scan.

## The child's messages

A child speaks only through framed lines on its standard error: `\x1ekafkade-testkit:<message>\n`, where `<message>` is
`started`, `stopped`, `finished ticks=<n> points=<names>`, `check ok` or `check failed <code>`. The parent reads
standard output and standard error at the same time, so neither can fill and block the child, and **drops every other
line**: it is never stored, shown or written to a file.

- `Finished` needs a `finished` message and a successful exit.
- A check passes only with exactly one `check ok` message and a successful exit. A malformed or repeated message fails
  the run as "bad message", and nothing from it is shown.
- A run that passes its timeout is killed and waited for, then fails.

## Failures

A failure names the test, the stop and how to repeat it, for example:

```text
create_survives_every_stop: stopped at tick 1834 of 5120 (seed 0x5eed0001, run 7)
repeat with KAFKADE_TESTKIT_STOP='create::interrupted::create_survives_every_stop@tick:1834'
```

`KAFKADE_TESTKIT_STOP=<test name>@point:<name>` or `@tick:<k>` runs only that stop, and only in the named test; other
interruption tests run as usual. `Interruption::try_run_stop` does the same from code. It fails as:

| Failure | When |
| --- | --- |
| The test's check failed | its fixed code, or "the check failed" if it panicked |
| Witness changed or missing | the file's first bytes differ, or it is gone |
| Scan failed | the scan's report ([scanner](scanner.md)) |
| Not repeatable | a replayed run ended before its point or tick |
| Expected points or ticks missing | the count run didn't reach them |
| Child didn't run the test | no `started` message; the report gives the name it ran |
| Child failed | the operation panicked or the child exited unsuccessfully |
| Bad message | a child sent a malformed or repeated framed message, or no check result |
| Timed out | a run passed its timeout |

**No text from the operation or the check reaches a failure, `Debug`, a file or the test's output.** Only the framed
messages and the check's fixed code cross from a child. To see what an operation prints, run it as an ordinary test.
The run's folder, kept after a failure, holds only the test's made-up data.

## What it doesn't cover

- Losing power, since the system keeps what a stopped process wrote.
- Stops inside SQLite's page writes during a commit, which run between ticks; named points mark its edges where the
  test can place them.
- Operations that use more than one thread, or that don't use made-up, fixed data. Their ticks don't repeat. That is a
  precondition on the test; the check catches it only when a replay ends before its stop, as "not repeatable".
