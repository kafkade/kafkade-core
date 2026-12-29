# Research: keeping SQLite's temporary storage in memory

Each item answers a question the plan depends on. "Verified" means checked on this repository's builds on 2026-12-28
with a throwaway test that wasn't kept, or read in the SQLite source that `libsqlite3-sys` 0.41 bundles
(`sqlite3/sqlite3.c`). SQLCipher is a fork of SQLite and doesn't change these parts; the SQLCipher build was checked by
running, not by reading its source.

## R1: Where SQLite decides between memory and a file

**Finding** (verified, source): one function, `sqlite3TempInMemory`, decides from the built-in setting
(`SQLITE_TEMP_STORE`) and the connection's setting (`PRAGMA temp_store`: 0 default, 1 file, 2 memory):

| Built-in | Connection 0 | Connection 1 | Connection 2 |
| --- | --- | --- | --- |
| 0 | file | file | file |
| 1 | file | file | **memory** |
| 2 | memory | **file** | memory |
| 3 | memory | memory | memory |

Every kind of temporary storage the spec names asks it:

- **Temporary databases**, including temporary tables and indexes and the database `VACUUM` builds into: a database
  opened with an empty name is kept in memory when it answers yes.
- **Statement journals**: a write transaction passes its answer to the pager, which then never spills the statement
  journal to a file.
- **The sorter**, used by `ORDER BY`, `GROUP BY` and `CREATE INDEX`: when it answers yes, it sets no spill size and
  uses no worker threads, so it never writes a temporary file.

**Decision**: asking each connection for memory (2) is enough with built-in settings 1, 2 and 3. Only 0 can't be
helped.

## R2: What a connection reports

**Finding** (verified, source and run): `PRAGMA temp_store` reports the connection's own value, not the answer of
R1. With built-in 0, setting 2 is accepted and reported back as 2, and temporary storage still goes to files. A read
back alone can't prove where temporary storage goes.

Setting it fails with "temporary storage cannot be changed from within a transaction" when the connection has a
temporary database and a transaction is open (verified). A fresh connection has neither. Changing it closes the
connection's temporary database, if any, and resets its schema; on a fresh connection there is nothing to close.

**Decision**: set it first, on a fresh connection, before the key or any read. Check the built-in setting separately
(R3). Treat an unreadable value, or any value other than 2 after setting it, as a refusal.

## R3: Reading the built-in setting

**Finding** (verified, source and run): `PRAGMA compile_options` lists `TEMP_STORE=<n>` always, because SQLite defines
a default of 1 when the build doesn't. It reports `TEMP_STORE=2` with this repository's SQLCipher test build, and
`TEMP_STORE=1` with the plain bundled SQLite. A build with `SQLITE_OMIT_COMPILEOPTION_DIAGS` reports no options at
all. A build that sets it to 3 on Android (as `libsqlite3-sys` does) reports `TEMP_STORE=3`.

**Decision**: refuse unless exactly one option is `TEMP_STORE=` followed by one of `1`, `2` or `3`. No options, no such
option, two of them, `0`, or anything else is refused (spec D1 option C, FR-001, FR-002).

## R4: An unknown pragma

**Finding** (verified, run): a pragma the build doesn't have, such as `temp_store` in a build with
`SQLITE_OMIT_PAGER_PRAGMAS`, returns no row and no error.

**Decision**: no row when reading `temp_store` back is a refusal, the same as a value other than 2.

## R5: Where the checks run

**Finding** (read in this repository): every connection `kafkade-store` opens to a library passes through
`open::prove` (the read-only check, the writable open, and `repair_key_check`'s read-only check), except the one
`create::make` opens to build the empty database, which runs `VACUUM`. `engine::check` runs first, on an in-memory
connection, before any file is touched.

**Decision**:

- In `engine::check`, after the existing L1 to L3 checks so their results don't change: read the built-in setting
  (R3), then set and read back on the in-memory connection (R2). A refusal there touches no file (spec User Story 3,
  scenario 2).
- In `prove` and `make`: set and read back on the fresh connection before the key is applied. A refusal there closes
  the connection; `open` changes nothing, as for any refusal, and `create` removes its temporary database as it
  already does when `make` fails.

## R6: How rows that need another build are tested

**Finding**: building SQLCipher again with another `SQLITE_TEMP_STORE` for tests would add a build and a feature to
CI; `libsqlite3-sys` takes extra flags only through an environment variable for the whole build. Row L2 already tests
an older SQLCipher through its decision function.

**Decision**: L19 and L20 are tested through the two decision functions, with every value R3 and R2 name, in both
builds. The SQLCipher build adds tests that every library `create` and `open` return reports `TEMP_STORE=2` and
`temp_store` 2, and the plain build's L1 tests still pass unchanged.

## R7: Memory

**Finding**: with temporary storage in memory, a sort or a new index of a large table holds it all in memory. The
libraries of these apps are measured in megabytes. kora has run with `temp_store = MEMORY`.

**Decision**: no limit (spec, out of scope).

## R8: Release

**Finding**: `UnsafeEngine` is `#[non_exhaustive]`, so a new kind doesn't break an app's code. No app's build is known
to use built-in 0; each uses `rusqlite`'s bundled SQLCipher (2). [Conventions](../../docs/conventions.md#releases):
before 1.0, a change that doesn't break apps raises the last number.

**Decision**: the change suits `v0.2.2`. The maintainer chooses the number at release.
