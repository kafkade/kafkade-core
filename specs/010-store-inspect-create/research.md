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
| WAL format, `-wal` without `-shm` | — | — | `readonly_shm=1`: `CANTOPEN` on Unix, unchanged; Windows creates the index, so opening refuses first (spec 005) |
| WAL format, `-wal` with a `-shm` of zeros | — | — | `readonly_shm=1`: reads the log, unchanged (`readonly_probe.rs`, `a_log_with_a_usable_index_…`) |
| Rollback format, an empty stray `-wal` | — | — | `readonly_shm=1`: reads, unchanged, on macOS and Windows |
| WAL format, an empty stray `-wal` and no `-shm` | — | — | `readonly_shm=1`: `CANTOPEN`, unchanged, on Unix; on Windows it reads, creating `-shm` (CI, 2026-12-29), so opening's Windows rule refuses first |
| Rollback format, a writer in another process part way through a write, its pages spilled to the file | busy (with no busy timeout) | **reads past the write, with no error** | — |

The last row (verified across two processes, 2026-12-29) means a `nolock` read can't be trusted for anything it
reads: without locks it doesn't see a writer, and reads a file that is being changed.

**Decision**: the `nolock` probe only tells the formats apart; it reports nothing else. Inspecting reads in these
steps, and opening's read-only check uses the same for the no-log cases (plan P2, FR-022):

1. **A log is present**: read with `readonly_shm=1`, as opening does today, including its Windows rule that a log
   without its index needs repair before SQLite sees the files. Only a missing index needs repair; an index of zeros
   is read without change.
2. **No log**: a probe with `mode=ro&nolock=1`, keeping SQLite's extended result code. Exactly `SQLITE_CANTOPEN` on
   the first read after the key means the header says write-ahead log and no journal is hot (SQLite checks for a hot
   journal before it looks at the format). A read, `SQLITE_READONLY_ROLLBACK` or `SQLITE_NOTADB` means rollback format
   as far as the file says, and step 3 decides. Any other result is reported as the database error it is, never as a
   format. Inspecting does this with or without a journal; opening needs it only when a journal is present.
3. **Rollback format**: a locked read-only read with no busy timeout. It reports busy, a journal to roll back, doesn't
   open, or the values. It is safe: the file's header says write-ahead log only after a writer has written page 1,
   which it does while holding an exclusive lock, so this read is then busy instead. Opening without a journal keeps
   its immutable read (spec 005), since no write can be in progress without a journal.
4. **Write-ahead-log format with no log**: an immutable read. With no log, the database file holds everything, and
   any journal isn't hot.

**Precondition** (independent review, 2026-12-29): these steps are separate observations. A process that switches the
library's journal format and closes between step 2 and step 3 can make step 3's locked read create `-shm` and `-wal`;
a log that appears or disappears between the listing and step 1 or 4 can make the chosen mode wrong. Checking again
afterwards can't undo a write. A writer that keeps the format but creates or removes `-wal` or `-shm`, checkpoints or
recovers has the same effect. So inspecting and opening rely on the app serializing launch: nothing else, in any process or connection, writes to the library, checkpoints or recovers it, changes its journal format, or creates or removes its journal files during the call. Opening
already relied on this for spec 005's modes. The documentation, the format and rows L21 and L27 say so (independent
review, round 2).

**Alternatives considered**: opening's existing modes (they write in the WAL-format-with-journal state); immutable
alone (it reads past a hot journal, and can't tell the formats apart, R2); reading values through the `nolock` probe
(it reads past a live write); a lock held across the steps (SQLite offers none to a read-only connection that doesn't
also risk the writes this avoids).

## R2: Reading the journal format

**Finding** (verified): SQLite keeps only one fact about the journal in the file: rollback or write-ahead log
(header bytes 18 and 19). `PRAGMA journal_mode` reports the connection's mode, not the file's: an immutable connection
says `delete` for a WAL-format library. SQLCipher encrypts page 1 apart from its salt, so the header bytes can't be
read from the file, and the bundled build has no `sqlite_dbpage` table to read the decrypted page (it has
`ENABLE_DBSTAT_VTAB` only).

**Decision**: inspecting reports the **journal format**, rollback or write-ahead log, from R1: a log read with
`readonly_shm=1` reports `wal`; the `nolock` probe reading means rollback; its `CANTOPEN` means write-ahead log. This
is what the file actually records, and it answers kora's P14 (an incoming WAL-format library). Rollback journal
variants such as `persist` or `truncate` are a connection's setting and aren't in the file.

**Verified on Windows** (the **Store on Windows** job, run 52619497484, 2026-12-29): the `nolock` probe's `CANTOPEN`,
R11's keyless read, and the reads with another process holding the library all behave as on macOS. The one difference
is an empty stray `-wal` beside a WAL-format library with no `-shm`, in the table above, which opening's existing
Windows rule already refuses before SQLite sees the files (plan Revision 3).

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

**Decision**: the byte-for-byte promise (spec SC-001, row L21) covers every state with no connection open in the same
process, and the database, log and key check in every state. The documentation says to inspect before opening, and that
inspecting while this process holds the library may update the log's index, which SQLite owns.

**Also**: R1's `nolock` probe reads past a writer in another process part way through a write, so its result is used
only to choose the format, and the locked read that follows reports busy. A report is a snapshot, and the
documentation says so. A connection in the same process has a worse problem than a read mark, which R11 covers.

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
needs no set, and an invalid set is the runner's existing `StoreError::InvalidSet`. The three values are read by the
runner's own header read inside one read transaction, with its conversion of SQLite's signed numbers, so they come
from one snapshot.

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

## R10: Opening has the same stray-journal state

**Finding** (verified, R1): `open`'s read-only check uses plain `mode=ro` when a journal is present, so for a
WAL-format library with a stray journal it creates `-shm` and `-wal` before deciding. When it then opens the library,
which is the usual result, those files would have appeared anyway. Only if the writable open then fails, for example
as busy, does a result other than `Opened` leave them behind.

**Decision**: fixed in this spec. The maintainer chose plan P2 option B, and the spec gained FR-022 and row L27:
opening's read-only check uses R1's steps when a journal is present without a log, so every refusal it makes leaves
the files as they were. A failure of the writable open itself, such as busy or can't write, after a read-only check
that passed is unchanged: SQLite may already have made `-shm` and `-wal` for a WAL-format library by then, as before
this spec. The tests stop opening between the two to prove the read-only check's part (plan Revision 2).

## R11: Opening the database file outside SQLite

**Finding** (source, independent review 2026-12-29): `files::read_start` opens the database with `std::fs::File` to
read 16 bytes, and `open` calls it first; `inspect` was planned to. On POSIX systems, closing any descriptor of a file
releases every lock the process holds on it, including those of SQLite connections the app already has open
([SQLite: "How To Corrupt An SQLite Database File", section 2.2](https://www.sqlite.org/howtocorrupt.html)). SQLite
avoids this for its own descriptors; it can't for one this package opens. An app that opens or inspects while it
holds the library would lose its locks, and another process could then write at the same time.

**Finding** (verified, 2026-12-29): a read-only SQLite connection **without a key**, immutable or with `nolock=1`,
reads an unencrypted SQLite database (`sqlite_schema` count) and gets `SQLITE_NOTADB` from an encrypted library, a
WAL-format one, and a file of other bytes, changing nothing in every case.

**Decision**: neither `open` nor `inspect` opens the database file except through SQLite (spec FR-023). An empty file
is recognised from `symlink_metadata`'s size, which opens nothing. An unencrypted SQLite database is recognised by a
keyless immutable read-only read, with temporary storage in memory like every connection this package opens, run when
the keyed read-only check finds that the database doesn't open, and before any repair. Its result decides exactly:
it reads → `NotEncrypted`, whatever the journal (an immutable read ignores a hot journal, so an unencrypted database
with one is `NotEncrypted` whether repair is allowed or not, and is never repaired); exactly `SQLITE_NOTADB` → the
existing decision continues (the key check table, or the repair); any other result → that database error, with no
repair. Rows L5 and L6 keep their results; the new row L28 proves a connection in the
same process keeps its locks. Windows locks belong to each handle, so the fix matters on POSIX; the tests run on both.

**Alternatives considered**: documenting "never open or inspect while holding the library" (an app can't easily see
every connection it holds, and the failure is silent corruption); keeping the descriptor open (the lock is released on
any close, whenever it happens).

## R12: Two creations at one path

**Finding** (source, independent review 2026-12-29): `create` removes every name starting with the database's name and
`.creating-` before making its own. A second `create` at the same path, running while the first migrates, removes the
first one's temporary database. The first keeps writing the unlinked file through its open connection; its hard link
then fails because the temporary name is gone, so it returns "nothing published". The second publishes its own.

**Decision**: the guarantee that matters holds: a library at the path is always at its creation step. The spec's edge
case is corrected: apps serialize creating at one path, as they serialize launch, and the result for a creation that
runs at the same time as another isn't promised.

**Finding** (round 2): `remove_leftovers` removes every regular file whose name merely starts with the database's name
and the prefix, so creating `library.db` would remove an unrelated `library.db.creating-archive`.

**Decision**: a leftover is exactly the generated grammar: the database's file name, the prefix, exactly 16 lowercase
hexadecimal digits, and, for a creation leftover only, an optional `-journal`; nothing else. `LibraryPaths::leftover`
and the removal use the same match, on the name's bytes without lossy conversion. Any other name is left alone. Applied with the recommended option, on the maintainer's instruction
"go ahead and apply the remediations"; the alternative, each creation owning its leftovers, would need a lock or a
naming scheme that this package doesn't have.

## R13: Links and other non-files at a library's paths

**Finding** (source): `read_start` and `read_key_check` follow symbolic links, and a failed read of a key check that
exists is "unreadable", but a dangling link reads as "not found".

**Decision**: inspecting takes presence from `symlink_metadata`, which never follows a link, and never reads through a
name that isn't a regular file. A database path that isn't a regular file is reported as `Database::NotAFile`, with
nothing read. A key check path that exists but isn't a readable regular file is reported as needing repair, never as
absent. Opening keeps its existing behaviour for links; this spec doesn't change it.
