# Research: Let an app write its first rows before a new library appears

Each entry answers a question the [spec](spec.md) left to planning, verified against this repository's code on
2027-01-01.

## R1: Where the app step runs in creating (D2 A)

**Finding** (`create.rs`, `runner.rs`): `create` makes the database under a temporary name (`make`), migrates it with
`MigrationSet::migrate_to`, which commits each step in its own `IMMEDIATE` transaction, then closes and syncs it
(`finish`), links it into place, and writes the key check. Stop points sit after making, after migrating, after the
link and after the key check.

**Decision**: after `migrate_to` and before `finish`, on the same connection: open an `IMMEDIATE` transaction, read the
protected values (R3), hand the transaction to the app step, check the values again, then commit. Two new stop points:
"first rows written", before the commit, and "first rows committed", after it. Everything after is as today: close,
sync, link, key check.

**Rationale**: the step sees the schema of the creation step and nothing else can reach the temporary database, so it
never waits or blocks. Its rows commit before the file is closed and synced, so they are in the file that is linked
into place (FR-002). A stop anywhere before the link leaves only the temporary name, a leftover (FR-003).

**Alternatives**: inside the last migration's transaction (D2 B, not chosen); after publishing, in the store (the gap
itself).

## R2: The app step's shape and its failure (FR-004, D3 A)

**Finding**: the store already exposes `rusqlite` to apps (`Library::into_connection`), and `CreateError` is
`#[non_exhaustive]`.

**Decision**: a new function beside `create`, taking the same values and the step as a closure that gets
`&rusqlite::Transaction` and returns `Result<(), E>`, with the app's own `E`. It returns
`Result<Library, CreateWithError<E>>`, where `CreateWithError` is either `Store(CreateError)` or `FirstRows(E)`. On
`FirstRows`, the store rolls the transaction back, removes the temporary database, and returns `E` untouched.
`create` stays as it is and doesn't run the new stop points, so its interruption test's list of points doesn't change
(FR-007).

**Rationale**: a shared reference to the transaction can't call `commit` or `rollback`, which need the transaction by
value, so the usual way to end it is closed off (FR-006); R3 catches the rest. The app's error type stays the app's,
and the store never formats it (FR-008).

## R3: What the store checks after the step (FR-005, FR-006)

**Finding**: the runner reads `application_id` and `user_version` with `read_header`; `engine` sets and reads back
`temp_store`; a connection reports its journal mode with `PRAGMA journal_mode`; `rusqlite`'s `Connection::is_autocommit`
is `true` once a transaction has ended.

**Probed** (2027-01-01, SQLCipher through `rusqlite` 0.44, a step inside an `IMMEDIATE` transaction that had written a
row): `PRAGMA journal_mode` to `WAL`, `TRUNCATE` or `OFF` is ignored, returning the old mode, which stays; `PRAGMA
temp_store = FILE` takes effect; `user_version` and `application_id` change; SQLCipher's `PRAGMA rekey` succeeds and the
transaction commits; `COMMIT` as SQL ends the transaction, and the connection is in autocommit.

**Decision**: before the step, read the header (the migration marks) and `PRAGMA temp_store`; after it, refuse with a new `CreateError::FirstRowsRefused(FirstRowsChange)` if the connection is back in autocommit
(the step ran `COMMIT`, `ROLLBACK` or `END` as SQL), or if either value differs. The journal format needs no check:
SQLite keeps it inside the transaction, as probed, and row L50 tests that. Then commit, close, and **reopen the
temporary database with the key** to read its header again: if it doesn't open, or the header differs, refuse too.
On any refusal, remove the temporary database; nothing appears at the path.

**Rationale**: these are what the store's promises at the path rest on. The reopen catches what no value read on the
open connection shows: a step that changed the key with SQLCipher's `PRAGMA rekey`, which the probe shows succeeds, which would publish a library the
key check's key doesn't open. This adds "its key" to FR-005's list, a spec amendment the maintainer accepted with the plan on 2027-01-01.

**Alternatives**: an SQLite authorizer that forbids `PRAGMA`, `ATTACH` and transaction statements during the step
(needs `rusqlite`'s `hooks` feature, which the store doesn't turn on, and it would still have to allow what apps
legitimately do); checking the schema too (the spec leaves schema to the migrations and doesn't protect it; a step that
creates a table is the app's mistake, not the store's promise).

## R4: Testing every stop (FR-009, SC-001)

**Finding**: `create.rs`'s kill test uses `kafkade_testkit::interrupt::Interruption` with the stop points, and
`files::tests::stop_point` also injects failures.

**Decision**: a kill test for the new call, with a made-up step that writes made-up rows, stopped at each of its points
(creating's, the runner's "before the commit of a step", and the two new ones); after each, the path holds no library
files, or a library that opens with every first row. An injection test for each new point. Row tests in
`tests/create.rs` for the new rows, and a secrecy test that no `CreateWithError::Store` or `FirstRowsRefused` text holds
a path, a key or SQL.

## R5: What else changes

**Decision**: no new dependency and no `unsafe`. The vault format's "Creating" text and new rows (see
[contracts/format.md](contracts/format.md)) go first. The change adds to the interface and breaks nothing, so the
release is a patch, numbered by the maintainer. Swift doesn't change.
