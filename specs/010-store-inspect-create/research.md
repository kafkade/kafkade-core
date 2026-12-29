# Research: inspecting a library, and creating one that appears only when migrated

Each item answers a question the plan depends on. "Verified" means checked on this repository's SQLCipher build
(`rusqlite` 0.44, `bundled-sqlcipher-vendored-openssl`) on macOS on 2026-12-29, with a throwaway test that wasn't
kept. Every library was made up, in a temporary folder. "Unverified on Windows" means the same test must run in the
**Store on Windows** job before the plan relies on it there; the first implementation tasks pin each finding as a kept
test in [`tests/readonly_probe.rs`](../../crates/kafkade-store/tests/readonly_probe.rs) so both platforms check it.

## R1: How to read a library without changing any file

The existing read-only check ([`open.rs`](../../crates/kafkade-store/src/open.rs) `read_only_check`) picks a mode from
the files present: immutable with no journal and no log, plain read-only with a rollback journal, and read-only with
`readonly_shm=1` with a log. Spec 005 verified it changes nothing in the states it was tested with.

**Finding** (verified): one state it doesn't cover. A library in **write-ahead-log format** with a stray `-journal` and
no `-wal` is opened in plain read-only mode, and SQLite then creates `-shm` and `-wal` beside it, for an empty journal
and for a 512-byte one of zeros. The same read with `nolock=1` added changes nothing and fails with `SQLITE_CANTOPEN`.

| State (no other connection) | Plain `mode=ro` | `mode=ro&nolock=1` | `immutable=1` |
| --- | --- | --- | --- |
| Rollback format, no side files | reads, unchanged | reads, unchanged | reads, unchanged |
| Rollback format, stray journal (empty or zeros) | reads, unchanged | reads, unchanged | — |
| Rollback format, hot journal | `READONLY_ROLLBACK`, unchanged | — | reads the half-written file |
| WAL format, no side files | creates `-shm` and `-wal` | `CANTOPEN`, unchanged | reads, unchanged |
| WAL format, stray journal | **creates `-shm` and `-wal`** | `CANTOPEN`, unchanged | — |
| WAL format, `-shm` only | — | `CANTOPEN`, unchanged | reads, unchanged |
| WAL format, `-wal` and a usable `-shm` | — | — | `readonly_shm=1`: reads, unchanged (spec 005) |
| WAL format, `-wal` without `-shm`, or a zeroed `-shm` | — | — | `readonly_shm=1`: `CANTOPEN`, unchanged (spec 005) |
| Rollback format, a writer in another process part way through a write, its pages spilled to the file | busy (with no busy timeout) | **reads past the write, with no error** | — |

The last row (verified across two processes, 2026-12-29) means a `nolock` read can't be trusted for anything it
reads: without locks it doesn't see a writer, and reads a file that is being changed.

**Decision**: the `nolock` probe only tells the formats apart; it reports nothing else. Inspecting reads in these
steps, and opening's read-only check uses the same for the no-log cases (plan P2, FR-022):

1. **A log is present**: read with `readonly_shm=1`, as opening does today, including its Windows rule that a log
   without its index needs repair before SQLite sees the files.
2. **No log**: a probe with `mode=ro&nolock=1`. `CANTOPEN` means the header says write-ahead log and no journal is hot
   (SQLite checks for a hot journal before it looks at the format). Any other result means rollback format, as far as
   the file says. Inspecting does this with or without a journal; opening needs it only when a journal is present.
3. **Rollback format**: a locked read-only read with no busy timeout. It reports busy, a journal to roll back, doesn't
   open, or the values. It is safe: the file's header says write-ahead log only after a writer has written page 1,
   which it does while holding an exclusive lock, so this read is then busy instead. Opening without a journal keeps
   its immutable read (spec 005), since no write can be in progress without a journal.
4. **Write-ahead-log format with no log**: an immutable read. With no log, the database file holds everything, and
   any journal isn't hot.

**Alternatives considered**: opening's existing modes (they write in the WAL-format-with-journal state); immutable
alone (it reads past a hot journal, and can't tell the formats apart, R2); reading values through the `nolock` probe
(it reads past a live write).

## R2: Reading the journal mode

**Finding** (verified): SQLite keeps only one fact about the journal in the file: rollback or write-ahead log
(header bytes 18 and 19). `PRAGMA journal_mode` reports the connection's mode, not the file's: an immutable connection
says `delete` for a WAL-format library. SQLCipher encrypts page 1 apart from its salt, so the header bytes can't be
read from the file, and the bundled build has no `sqlite_dbpage` table to read the decrypted page (it has
`ENABLE_DBSTAT_VTAB` only).

**Decision**: inspecting reports the **journal format**, rollback or write-ahead log, from R1: a log read with
`readonly_shm=1` reports `wal`; the `nolock` probe reading means rollback; its `CANTOPEN` means write-ahead log. This
is what the file actually records, and it answers kora's P14 (an incoming WAL-format library). Rollback journal
variants such as `persist` or `truncate` are a connection's setting and aren't in the file.

**Unverified on Windows**: the `nolock` probe's `CANTOPEN`. The kept test runs there; if Windows differs, the plan
gains a revision before inspecting ships.

## R3: Spec D3, option B: rolling back a copy in memory

The maintainer chose option C (report "needs repair" with the reason), with B adopted only if research shows no byte
reaches the disk.

**Finding**: B has no safe route in this package.

- SQLite rolls back a hot journal only through its pager, reading the journal **file** beside the database through
  the VFS. An in-memory database (`sqlite3_deserialize`, the `memdb` VFS) has no journal file to roll back from.
- Doing it in memory therefore needs either a custom VFS that serves the database and journal from memory, which
  needs `unsafe` FFI in a crate that allows it only in its key module (spec 005, plan P1); or reimplementing SQLite's
  journal format and rollback (headers, sector sizes, checksums, super-journals), which this package must not get
  wrong silently.
- Copying the files elsewhere on disk to roll them back writes bytes to the disk, which D3 rules out.

**Decision**: option C. A hot journal is reported as needing repair, with the reason; no header values. Option A was
already refused by the boundary on cryptography.

## R4: A connection held open by the same process

**Finding** (verified): with a writer holding a WAL-format library open **in another process**, inspecting with
`readonly_shm=1` reads its last write and changes no file. With the writer **in the same process**, the first read
changed `-shm`'s content: SQLite shares one mapping of the index between all connections of a process, so the reader
used the writer's read-write mapping and recorded a read mark. The database and the log didn't change.

**Decision**: the byte-for-byte promise (spec SC-001) covers every state with no connection open in the same process,
and the database, log and key check in every state. The documentation says to inspect before opening, and that
inspecting while this process holds the library may update the log's index, which SQLite owns.

**Also**: R1's `nolock` probe reads past a writer in another process part way through a write, so its result is used
only to choose the format, and the locked read that follows reports busy. A report is a snapshot, and the
documentation says so.

## R5: Running the migrations on the temporary database

**Finding** (verified): after `create`'s existing `VACUUM`, `MigrationSet::migrate_to` runs on the same connection to
the temporary database (`library.db.creating-<16 hex>`) and leaves `user_version` at the step and `application_id` at
the set's mark. While a step runs, SQLite's journal for it is `library.db.creating-<16 hex>-journal`, which starts with
the leftover prefix; in the default rollback mode it is deleted when the step commits, and the runner refuses steps
that change the journal mode.

**Decision**: `create` checks the set and step first, makes the temporary database as today, migrates it on the same
connection, closes it, syncs it, and only then publishes. A stop or failure before publishing leaves only names that
start with `.creating-`, which the next `create` already removes ([`files.rs`](../../crates/kafkade-store/src/files.rs)
`remove_leftovers`, files only). Interruption tests stop at the runner's existing points, before and after each step's
commit, as well as at `create`'s own.

**Alternatives considered**: migrating after publishing (today's problem); publishing under a second temporary name
and renaming (one more step, no gain over the hard link).

## R6: When the library counts as published, and what a failure says

**Finding** (source): publishing is a hard link from the temporary name to the path, which fails if the path exists;
then the temporary name is removed and the folder synced. The key check is then written in one step: a temporary file,
a rename, a folder sync. Every failure today is an `OpenError`, whichever side of the link it happens on.

**Decision**: `create` returns a new `CreateError` that names the stage:

| Failure | Stage reported |
| --- | --- |
| Set or step invalid; unsafe database code; a library file present; making or migrating the temporary database; the link itself | Nothing published |
| Removing the temporary name, or syncing the folder, after the link | Published, without its key check |
| Making or writing the key check before its rename | Published, without its key check |
| The folder sync after the key check's rename | Published, with its key check |
| The final open | Published, with its key check |

A sync that fails after a link or rename means the name may not survive a power loss; the library is there now, so
the app opens it, as the format says.

## R7: Where a library stands against a migration set, without a writable connection

**Finding** (source): `MigrationSet::progress` already classifies from three values: `application_id`,
`user_version`, and whether the schema has objects. It reports refusals (another set, ahead, unmarked) as errors.

**Decision**: inspecting reads those three values once, and the report offers the standing against any set the app
passes, as a pure function over them: not started, part way, complete, newer, another set's, unmarked but not empty,
or unmarked but numbered. It shares the runner's classification, so the two can't disagree. `inspect` itself then
needs no set, and an invalid set is the runner's existing `StoreError::InvalidSet`.

## R8: Making the names public

**Finding** (source): the names live in the private `LibraryFiles` and in two constants, `.creating-` and
`.kchk.tmp-`. kora matches both by hand (its research R23).

**Decision**: a public `LibraryPaths` built from the database's path, with the database, journal, log, log index and
key check paths, and a way to tell whether a file name in the folder is one of this library's leftovers and which
kind. The two prefixes become public constants. The private type becomes this one.

## R9: Release

**Finding**: D1 changes `create`'s signature and error type, so every app that calls it changes. Before 1.0 that
raises the middle number ([conventions](../../docs/conventions.md#releases)).

**Decision**: the changelog entry says what breaks and how to move. The maintainer chooses the number and cuts the
release. Whether the release records a fixed security problem is P1 in the plan.

## R10: Opening has the same stray-journal state (not changed here)

**Finding** (verified, R1): `open`'s read-only check uses plain `mode=ro` when a journal is present, so for a
WAL-format library with a stray journal it creates `-shm` and `-wal` before deciding. When it then opens the library,
which is the usual result, those files would have appeared anyway. Only if the writable open then fails, for example
as busy, does a result other than `Opened` leave them behind.

**Decision**: fixed in this spec. The maintainer chose plan P2 option B, and the spec gained FR-022 and row L27:
opening's read-only check uses R1's steps when a journal is present without a log.
