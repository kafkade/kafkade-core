# Research: kafkade-testkit with the plaintext scanner and the shared checks

Each entry gives the decision, why, and what else was weighed. Checked on 2026-12-27. kora's and fond's code was read
to learn what it does; nothing is copied from it.

## R1: Stops that repeat exactly

**Decision**: Two kinds of stop, both counted by the operation itself rather than by time (spec D2, option C):

- **Named points**: the code under test calls `point("name")` between its steps.
- **Ticks**: the code under test calls `tick()` from a hook that fires often. For SQLite, that hook is the connection's
  progress handler (`rusqlite`'s `progress_handler`, behind its `hooks` feature), which SQLite calls every *n* virtual
  machine steps. A seeded run stops at tick *K*, with *K* drawn from 1 to the total a first, unstopped run counted.

For a deterministic operation (fixed made-up data, one thread), tick *K* is the same moment in every run, so the seed or
the tick number reproduces the stop exactly (FR-017, SC-006). The harness checks this: if a replayed run ends before its
tick or point, it fails with "not repeatable" instead of passing.

**Rationale**: A stop after a random delay, as the spec's D2 described option B, lands somewhere different on every run,
so its number wouldn't reproduce it. Ticks keep the coverage of random moments and make them repeatable. Plan
Revision 1 records this change to D2's wording.

**Reach**: points and ticks stop only code that calls them, and a test can tick only on a connection it holds.
`kafkade-store`'s `create` and `open` make their own connections and its runner commits inside, so their inner steps are
reached from the store's unit tests through test-only calls, as `create` already has; everyone else stops around them
([contract](contracts/interruption.md#in-the-code-under-test)).

**Alternatives considered**:

- Random delays: not repeatable.
- Intercepting each file write, through a SQLite VFS or system call hooks: exact, but needs unsafe code or
  platform-specific tools, which the workspace forbids.
- Named points only: misses the steps nobody marked, which D2 rejected.

**Limit**: SQLite doesn't call the progress handler while it writes pages during a commit, so ticks can't stop inside
one. Named points just before and after a commit cover that boundary, and the report says ticks are "between SQLite
steps".

## R2: How the process stops

**Decision**: The child process, on reaching its stop, writes one line to its standard output and waits. The parent reads
the line and kills it with `std::process::Child::kill`: `SIGKILL` on Unix and `TerminateProcess` on Windows. Neither can
be caught, so no destructor, `Drop` or exit handler runs, as in a crash. The parent then waits for the child to end
before checking anything.

**Rationale**: Portable, without unsafe code or platform crates. `std::process::abort` was weighed: it raises `SIGABRT`,
which macOS turns into a crash report for every run, and signal handlers can run.

**Limit**: The operating system keeps data written before the stop, even if it wasn't flushed, so this isn't a loss of
power (spec edge cases). Each report says so.

## R3: Running one test again in a child process

**Decision**: The harness runs the current test binary again (`std::env::current_exe()`) with `--exact <test name>
--include-ignored --nocapture --test-threads=1`, so an ignored test can use it too, and environment variables that say what to do. The same test function then runs in the
child, sees it is a child, and runs only the operation. The test's own name comes from a macro, `this_test!()`, which
reads the path of a function defined inside the test (`std::any::type_name_of_val`) and removes the crate's name.

**Rationale**: No dependency, and it works in unit and integration tests alike. `type_name_of_val` is stable since Rust
1.76; its text isn't promised to stay the same, so the harness checks that the child really ran the test (a `started`
message) and fails clearly with the name it tried if not. T004 tries it on `kafkade-store`'s unit-test target and an
integration-test target before anything relies on it.

**Protocol**: the child dispatches before running anything else in the test, so the parent's setup and check never run
there. It sends framed lines on standard error, which the parent reads together with standard output so neither pipe
fills; other lines are ignored. A finished run needs a successful exit; a run past its timeout is killed and waited
for ([contract](contracts/interruption.md#the-childs-messages)).

**Alternatives considered**: `rusty-fork` and similar crates do the same with a dependency and their own macro; a
separate helper binary would need each app to build one.

## R4: Searching many patterns in large files

**Decision**: The `aho-corasick` crate, with two automata built once per scan: one that ignores ASCII letter case
(markers in every encoding, secrets in hexadecimal) and one that doesn't (raw secret bytes, base64, byte lists). The search must report
**overlapping** matches (`find_overlapping_iter`, which needs `MatchKind::Standard`): the default search reports only
one of two matches that overlap, so a marker inside another pattern, or two forms sharing bytes, could be missed. Each
automaton pattern maps back to every pattern number and form whose bytes it is. Files are
read in 1 MiB pieces, each carrying the last *L* − 1 bytes of the one before, where *L* is the longest pattern, so a
match across pieces is still found (FR-013). Findings are kept as a set, so a match seen twice in the overlap counts once.
`aho-corasick` and `memchr` get `opt-level = 3` in the dev profile, as `argon2` already does, so the 1 GiB check runs at
release speed in tests (SC-008).

**Rationale**: One pass for all patterns, case folding that also works on UTF-16, since it folds only ASCII bytes and
leaves the zero bytes alone. Licensed `Unlicense OR MIT`, which `deny.toml` accepts through MIT. `memchr` is already in
the lock file.

**Alternatives considered**: `memchr::memmem` per pattern: one pass per pattern, about 30 per scan. Nothing: a naive
search is far too slow for 1 GiB.

## R5: Secrets in written form

**Decision**: For each secret, the scanner searches for:

- the raw bytes;
- hexadecimal, in either case (through the case-ignoring automaton);
- base64, standard and URL-safe. A secret inside a longer base64 text encodes differently depending on its offset modulo
  3, so the scanner searches for the stable middle of each of the three alignments. That also covers padded and unpadded
  forms, which differ only at the end;
- decimal byte lists joined by `", "` (Rust's and Swift's debug output) and by `","` (JSON).

Secrets must be at least 16 bytes, and markers at least 12 ASCII letters or digits (FR-008), so a chance match is
negligible.

## R6: SQLite's temporary files

**Finding**: SQLCipher encrypts the database and its journals but not other temporary files; Zetetic's
[design notes](https://www.zetetic.net/sqlcipher/design/) say to keep temporary storage in memory. `rusqlite`'s bundled
SQLCipher builds with `SQLITE_TEMP_STORE=2` (`libsqlite3-sys` 0.41 `build.rs`): memory by default, but
`PRAGMA temp_store = FILE` can still turn files on. On Unix, SQLite deletes a temporary file as soon as it creates it,
so a scan of the temporary folder can't see SQLite's, even while they exist. kora sets `temp_store = MEMORY` itself.

**Decision**: The scanner covers what is on disk to read: the library, its journals and key check, and the app's own
temporary and cache files. It sets the child's `TMPDIR` and `SQLITE_TMPDIR`, and on Windows `TMP` and `TEMP`, which SQLite
reads there through `GetTempPathW`, to a scanned folder, so anything that does stay is found. Whether temporary storage stays in memory isn't something a scan can prove. **This spec doesn't cover
it**; the maintainer may want a separate issue for `kafkade-store` to check or set it.

## R7: Telling that a library wasn't replaced

**Decision**: A `Witness` records the first 16 bytes of a file before an operation; after a stop, the file must exist
and start with the same bytes (FR-018). In a SQLCipher 4 database those bytes are its random salt, made when the file is
created and kept until the key changes, so a library made again in its place would differ. The testkit itself only
compares bytes; which file to watch is the test's choice.

**Limit**: An unencrypted SQLite file starts with a fixed text, so the witness proves nothing in the plain build; there,
the scan is the check.

## R8: How the crates depend on each other

**Decision**: `kafkade-testkit` has no `kafkade-*` crate among its normal dependencies. `kafkade-crypt` and `kafkade-store`
use it as a dev-dependency; it uses them as dev-dependencies for its own example (FR-024). Its `sqlcipher-tests` feature
turns on `kafkade-store/sqlcipher-tests`.

**Checked** on 2026-12-27 with throwaway workspaces: Cargo accepts a feature that names a dev-dependency's feature, and a
cycle made only of dev-dependencies, including a unit test in one crate that calls the other. Because the testkit
doesn't depend on them normally, there is only one copy of each crate in any test.

`kafkade-crypt`'s normal dependencies, which `scripts/check-crypt-deps.sh` checks, don't change.

## R9: The vector helper

**Decision**: The helper reads a vector file as JSON: the top-level `format`, `format_version` and `cases`, and in each
case `id`, `op`, `input`, `expect` and the optional `random` and `covers`, the fields `v0.json` uses today. It refuses an
unknown format name or version, no cases, a repeated id, or an unknown case field. A test reads inputs and expectations
through the case, which records each field it reads; a field nobody read fails the case by id and field name (spec User
Story 5).

A test routes **each case** by its content, not just its operation: one operation can have refusals the public
interface checks and successes that need fixed random bytes, as `with_new_password` and `with_new_code` do. In
`v0.json`, every case that needs fixed bytes has a `random` field, and none without one does (checked on 2026-12-27:
12 with, 135 without). The 11 `derive` cases also stay in the unit test, because `derive` is crate-private. So
`kafkade-crypt`'s unit test runs the 23 cases with `random` or `derive`, its integration test the other 124, each
asserts its own count, and together they are all 147 (FR-021). A refusal may stop before reading every input
field, so only a case that expects a refusal may leave input fields unread.

**Alternatives considered**: Typed structs per operation, with `serde`: stronger, but each format would need its own,
and the helper would know the formats.

## R10: What kora and fond do today

- **kora** (`crates/kora-trust-lab/src/scan.rs`): markers as UTF-8, UTF-16 in both byte orders and in names; findings by
  marker number; links not followed; one whole-file read at a time; letter case matters. Its vault test leaves a
  library mid-transaction in the same process and checks that only ciphertext remains.
- **fond** (`apple/FondApp/Tests/FondTests/PlaintextAtRestTests.swift`, `apple/scripts/scan-container.py`): one marker in
  every journey, a scan of the container, the export written outside it; the script scans a Simulator or device
  container from outside.

Neither searches for keys, ignores letter case, fails on an empty or unreadable folder, or hides a marker that appears in
a file's name from its report. The testkit adds those (FR-003, FR-007, FR-009).

## Verified

Checked on 2026-12-27 on macOS (Apple silicon), with the tests named.

- **R3, the child re-run** (T004): `this_test!()` gives libtest's name in an integration test
  (`crates/kafkade-testkit/tests/verify_first.rs`, `the_child_runs_this_test_and_never_the_setup`) and in
  `kafkade-store`'s unit-test binary (`files::tests::an_interruption_check_reaches_this_crate_s_unit_tests`), plain
  and with `sqlcipher-tests`. The setup ran three times, once for each run, and only in the parent.
- **R1, repeatable ticks** (T005, `a_tick_is_the_same_moment_in_every_run`): two runs to the end, and two stops at
  each of ticks 7 and 400, left the same database bytes and the same files with the same sizes; the two ticks left
  different files.
- **R2, what a kill leaves** (T006): killed in the middle of a rollback-journal transaction that had spilled pages,
  the child left a journal holding the made-up rows it saved, and opening the database rolled it back
  (`a_killed_transaction_leaves_a_hot_journal`). Killed after a commit in WAL mode with checkpoints off, the commit was
  only in the log, and opening read it (`a_killed_wal_writer_leaves_its_commit_in_the_log`).
- A replay of a tick the operation never reaches fails as "not repeatable", names the command to repeat it, and keeps
  the run's folder.
