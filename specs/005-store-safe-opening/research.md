# Research: Safe opening of an encrypted library in kafkade-store

Checked on 2026-12-27 against `rusqlite` 0.44.0, `libsqlite3-sys` 0.41.0 and `sqlcipher-src` 421.0.0 (SQLCipher 4.21.0
community, SQLite 3.54.1), the versions in this repository's `Cargo.lock`. Behaviour marked **verify first** is read
from SQLite's source and documentation, not yet run; the first tasks prove it with tests before anything relies on it.

## R1: Giving SQLCipher the key without SQL text

- **Decision**: Call SQLCipher's `sqlite3_key_v2` on the connection's handle, with the key in SQLCipher's raw-key form,
  `x'` followed by 64 lowercase hexadecimal digits and `'`, built in wiping memory. See P1 and P2.
- **Rationale**: The design says to apply the key "through the C API" (FR-003), so it never sits in a SQL statement,
  the statement cache or an error message. Passing the 32 bytes as they are would make SQLCipher treat them as a
  passphrase and run its key derivation over them; the raw-key form tells it to use them directly, as the format
  requires. `rusqlite` has no safe call for this; `rusqlite::ffi::sqlite3_key_v2` and `Connection::handle` are both
  `unsafe`. fond already applies its key this way, which shows it works with `rusqlite` 0.44; this plan writes its own
  code (no code is copied).
- **Alternatives considered**: `PRAGMA key = "x'…'"` (what rook, ldgr, toku and brega do; simpler and safe Rust, but
  the key passes through the SQL parser, against FR-003 and the design); `sqlite3_key` (the same, without naming the
  database; `_v2` is explicit about `main`).

## R2: Telling whether the linked SQLite is SQLCipher, and which one

- **Decision**: Before touching the file, on an in-memory connection, `PRAGMA cipher_version` must return a row whose
  version is at least the minimum (D2). Then that in-memory connection is keyed with a throwaway key, and
  `PRAGMA cipher_provider` must equal the provider the app named (verified on 2026-12-27: an in-memory connection
  answers `openssl` once keyed, and nothing before). The file's own connections check it again after keying. A build without this package's `sqlcipher` feature refuses the same way.
- **Rationale**: Plain SQLite returns no row for `cipher_version` and ignores `PRAGMA key`, which is the failure that
  would write plaintext. `cipher_version` returns text such as `4.21.0 community`; the leading dotted number is
  compared numerically. `cipher_provider` answers only once a key is attached, so it also proves the connection is
  keyed. SQLCipher's providers name themselves `commoncrypto`, `openssl` and `libtomcrypt`
  (`sqlcipher.c`, the `get_provider_name` functions). The bundled source in `sqlcipher-src` can build with
  libtomcrypt, so checking the provider is not a formality.
- **Alternatives considered**: `sqlite_version()` (says nothing about SQLCipher); `cipher_status` (reports a codec
  error state, not which library is linked; read as an extra check only).

## R3: Checking read-only without changing any file

- **Decision** (revised by the plan's Revision 1, after T006): the read-only check opens with `SQLITE_OPEN_READ_ONLY`,
  never `SQLITE_OPEN_CREATE`, choosing its mode from the files beside the database: `immutable=1` when there is no
  `-journal` and no `-wal`; plain read-only when there is a `-journal`; `readonly_shm=1` when there is a `-wal`. It
  applies the key and reads page 1 (`SELECT count(*) FROM sqlite_schema`). The tests record every file's size and
  SHA-256 before and after. The first decision, `readonly_shm=1` in every case, is below for the record; T006 showed
  it leaves files behind for a cleanly closed write-ahead-log library.
- **Rationale**: `SQLITE_OPEN_READ_ONLY` without `CREATE` can't make the main file (FR-001). `readonly_shm=1` stops
  the connection writing the write-ahead log's index; SQLite then reads the log into private memory if it must
  (SQLite's "read-only databases" rules in `wal.html`, and `readonly_shm` in `os_unix.c` of the bundled source). When
  SQLite can't read without first writing, it says so with extended codes: `SQLITE_READONLY_ROLLBACK` for a hot
  rollback journal, and `SQLITE_READONLY_RECOVERY` or `SQLITE_READONLY_CANTINIT` for a log that needs recovery. These
  become "needs repair" (FR-016).
- **Verify first**: whether a read-only open of a write-ahead-log library that was closed cleanly (no `-wal` or `-shm`
  left) creates empty side files. kora's prototype found that it does without `readonly_shm`, and removes them again.
  If it still does with `readonly_shm=1`, the check removes only files that didn't exist before it started, are empty,
  and that no other connection holds, after closing its own; if that can't be made safe, this goes back to the
  maintainer before the step is built.
- **Verified on 2026-12-27** (T006, `crates/kafkade-store/tests/readonly_probe.rs`, SQLCipher 4.21.0):

  | Library | Read-only | With `readonly_shm=1` | With `immutable=1` |
  | --- | --- | --- | --- |
  | Write-ahead log, closed cleanly | Opens, but leaves `-wal` and `-shm` behind | Fails (`SQLITE_CANTOPEN`), and leaves an empty `-wal` behind | Opens, nothing changes |
  | Rollback journal, closed cleanly | Opens, nothing changes | Not needed | Opens, nothing changes |
  | Hot rollback journal | `SQLITE_READONLY_ROLLBACK`, nothing changes | The same | **Reads past the journal** |
  | Log with frames, no `-shm` | Opens, but creates `-shm` | `SQLITE_CANTOPEN`, nothing changes | **Ignores the log's frames** |
  | Log with frames and a usable `-shm` | (not needed) | Opens and sees the frames, nothing changes | **Ignores the log's frames** |
  | Wrong key | `SQLITE_NOTADB`, nothing changes | (not needed) | `SQLITE_NOTADB`, nothing changes |

  So the decision above doesn't hold for the most common case, a write-ahead-log library closed cleanly: no
  read-only mode except `immutable=1` checks it without leaving files behind, and `immutable=1` is safe only when no
  journal or log is there. The files a plain read-only open leaves behind include a 32 KiB `-shm`, which isn't empty,
  so "remove them if empty" doesn't apply either. The plan's Revision 1, accepted, chooses the mode from the files
  present, as in the decision above.
- **Verified on Windows on 2026-12-28** (the **Store on Windows** CI job, SQLCipher 4.21.0): with `readonly_shm=1`
  and no `-shm`, SQLite's Windows code creates an empty `-shm` and reads, where Unix gives `SQLITE_CANTOPEN`.
  `winHandleOpen` in the bundled source opens the index with `OPEN_ALWAYS`, even read-only. The plan's Revision 2,
  accepted, has the check answer "needs repair" on Windows before SQLite sees a `-wal` without a `-shm`.
- **Alternatives considered**: `immutable=1` in every case (no locks and no journal checks, so a hot journal or a
  log would be read past; used only when neither exists); a read-write connection that only reads (SQLite rolls back a
  hot journal as soon as it reads, which is the silent repair the design forbids).

## R4: What "doesn't open" means

- **Decision**: After the key is applied, reading page 1 either succeeds ("opens"), or fails with `SQLITE_NOTADB`
  ("doesn't open"). Busy, locked, read-only and file errors are separate results, never "doesn't open". See P3.
- **Rationale**: SQLCipher checks each page's authentication code as it decrypts. With a wrong key or a changed page
  1, the first read fails with `SQLITE_NOTADB`. A changed later page shows up only when that page is read, during the
  app's own use, as a database error. The design asks to "read a page to prove it works", which is page 1.
- **Alternatives considered**: `PRAGMA cipher_integrity_check` on every open (checks every page; P3 option B).

## R5: Plain and empty files

- **Decision**: Before keying, read the first 16 bytes. An empty file is "not an encrypted library". A file that
  starts with `SQLite format 3` and a zero byte is an unencrypted SQLite database, and also "not an encrypted
  library". Anything else is treated as encrypted.
- **Rationale**: An empty file is a valid empty database to SQLite; opening it and then writing would create a library
  through the open path (against FR-001 and FR-014). SQLCipher 4's default settings encrypt the whole file, header
  included, so a library never starts with the plain header. Random bytes can't be told from an encrypted file with
  another key; the key check table handles those.

## R6: Creating so that an interruption leaves nothing half made

- **Decision**:
  1. Refuse if the database, `-journal`, `-wal`, `-shm` or `.kchk` exists.
  2. Create the database under a temporary name in the same folder, `<name>.creating-<16 hex>`, apply the key, check
     the provider, make SQLCipher write page 1, close, and sync the file.
  3. Put it in place with a hard link to the final name, which fails if that name appeared meanwhile, then remove the
     temporary name and sync the folder.
  4. Write the key check under a temporary name, sync, rename it to `<name>.kchk` and sync the folder.
  5. Open the new library through the normal open path and return it.
- **Rationale**: The database appears in one step, complete, and only after it is written (FR-010). If step 4 is
  interrupted, the library exists without its key check, which the format's table already handles: it opens and says
  the key check needs repair. The opposite order would leave a key check without a database, which `create` then
  refuses (FR-008), so an app could never finish. A hard link can't replace an existing file, unlike a rename. The
  leftover `.creating-` files of an interrupted create aren't a library, a journal or a key check; the next create
  removes them.
- **Verified on 2026-12-27** (T007, `readonly_probe.rs`): on a new keyed database, `VACUUM` writes page 1 (the file
  becomes 4,096 bytes), adds no schema, leaves `user_version` and `application_id` at 0, a wrong key then fails, and
  the migration runner accepts the file as empty and unmarked. `PRAGMA user_version = 0` and an empty
  `BEGIN IMMEDIATE; COMMIT;` also write page 1; `VACUUM` is used because it says what it does.
- **Verify first**: which statement makes SQLCipher write page 1 without adding schema or setting `user_version` or
  `application_id`, which belong to the migration runner. The likely answer is `VACUUM` on the empty database.
- **Alternatives considered**: create in place (an interruption leaves a partial file that later reads as damaged);
  rename instead of a hard link (replaces a file that appeared meanwhile).

## R7: Writing the key check safely

- **Decision**: Write to `<name>.kchk.tmp-<16 hex>`, sync it, rename over `<name>.kchk`, then sync the folder.
- **Rationale**: A rename within one folder replaces in one step on the platforms the apps use, so a reader sees the
  old key check or the new one (FR-019). A repair never replaces a key check whose version is newer than this build
  knows; `kafkade-crypt` reports that as `Unsupported`.

## R8: Testing interruptions

- **Decision**: Unit tests inside the crate stop `create` after each of its steps, through a hook that exists only
  under `#[cfg(test)]`, then open the path with the public functions and check the result (SC-005).
- **Rationale**: The same approach as `kafkade-crypt`'s fixed random source: nothing an app can reach. Killing a
  process mid-write would be closer to real life, but slower and not repeatable on CI.

## R9: The plain SQLite build

- **Decision**: The crate's tests run twice, as today: plain (bundled SQLite) and with `sqlcipher-tests`, which now
  also turns on the crate's own `sqlcipher` feature. On the plain build, every create and open is refused as
  unsafe database code, and the folder stays empty (SC-004).
- **Rationale**: It proves the refusal that protects an app which forgot to build SQLCipher, and keeps the runner's
  existing plain tests.

## R10: Dependencies

- **Decision**: `kafkade-store` adds `kafkade-crypt` (this workspace, same version) and `zeroize` 1.9, which
  `kafkade-crypt` already uses. Hashing for the before-and-after comparison uses `sha2` in tests only.
- **Rationale**: The key check and the key's type come from `kafkade-crypt` (spec assumption). No new third-party
  crate reaches apps. `cargo deny` and `scripts/check-crypt-deps.sh` are unaffected: `kafkade-crypt` gains no
  dependency.
