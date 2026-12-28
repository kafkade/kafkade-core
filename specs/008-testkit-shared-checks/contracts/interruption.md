# Contract: interruption checks

Module `kafkade_testkit::interrupt`. [Research R1 to R3](../research.md#r1-stops-that-repeat-exactly) explain the
choices.

## In the code under test

| Call | Does, when the process isn't a child of an interruption check | Does, in a child told to stop there |
| --- | --- | --- |
| `point("name")` | Nothing | Writes `kafkade-testkit:stopped` and waits to be killed |
| `tick()` | Nothing | The same, at its numbered call |

Both cost one cached environment check when unused. Names are constants in the code, never data. An app calls `tick()`
from SQLite's progress handler on the connection it is testing:

```rust
conn.progress_handler(1, Some(|| { kafkade_testkit::interrupt::tick(); false }))?;
```

## In the test

A test builds an `Interruption` and runs it with its own name, from `this_test!()`:

| Part | Runs in | Given |
| --- | --- | --- |
| `setup` | the parent, before each run, in a new empty folder | the folder |
| `operation` | the child | the folder |
| `check` | the parent, after each run | the folder and the `Stop` |
| `markers`, `secrets` | | scanned after every run (FR-016) |
| `extra_roots` | | folders under the run's folder to scan, besides the folder itself |
| `witness` | | a file whose first 16 bytes must be unchanged after every run, if it existed after `setup` (R7) |

`Stop` is `Point(name)`, `Tick(k)` or `Finished`.

## The runs

1. **Count**: one run without a stop. It records the named points reached, in order, and the number of ticks. An
   operation that fails or doesn't finish fails the check.
2. **Each named point** that was reached, in order.
3. **Seeded runs**: `KAFKADE_TESTKIT_RUNS` of them, 32 by default, each stopping at a tick drawn from 1 to the count,
   from a seed. The seed is fixed for each test, from its name, unless `KAFKADE_TESTKIT_SEED` sets another (P1).
4. **Finished**: the count run's folder is also checked, as `Stop::Finished`.

The child's `TMPDIR` and `SQLITE_TMPDIR` point to a `tmp` folder inside the run's folder, so temporary files that stay
are scanned too ([research R6](../research.md#r6-sqlites-temporary-files)).

After each run, the parent waits for the child to end, then runs the check, the witness and the scan, in that order.

## Failures

A failure names the test, the stop and how to repeat it, for example:

```text
create_survives_every_stop: stopped at tick 1834 of 5120 (seed 0x5eed0001, run 7)
repeat with KAFKADE_TESTKIT_STOP=tick:1834
```

`KAFKADE_TESTKIT_STOP=point:<name>` or `tick:<k>` runs only that stop. It fails as:

| Failure | When |
| --- | --- |
| The test's check failed | its message, which must not contain content or secrets |
| Witness changed or missing | the file's first bytes differ, or it is gone |
| Scan failed | the scan's report ([scanner](scanner.md)) |
| Not repeatable | a replayed run ended before its point or tick |
| Child didn't run the test | no `started` line; the report gives the name it ran |
| Timed out | a run didn't stop or finish within 60 seconds |

The child's own output is kept and shown only when a run fails, after the markers and secrets are replaced as the
scanner's report replaces them.

## What it doesn't cover

- Losing power, since the system keeps what a stopped process wrote.
- Stops inside SQLite's commit, between ticks; named points mark its edges.
- Operations that use more than one thread or don't use made-up, fixed data: their ticks don't repeat, and the check
  says "not repeatable".
