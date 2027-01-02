# Research: the pilots' shared cases M1 to M5

Each entry answers a question the [plan](plan.md) needed answered before design. "Verified" means run or read in this
repository on 2026-12-30; anything else says what still proves it.

## R1: Where a hot rollback journal is rolled back, and reading the header in the same snapshot (spec D1)

**Finding** (read): opening rolls a hot journal back in its writable open, at the first read after the key is applied:
`prove` runs `SELECT count(*) FROM sqlite_schema` ([`open.rs`](../../crates/kafkade-store/src/open.rs), `prove`),
SQLite finds the hot journal while taking its shared lock, takes the exclusive lock, plays the journal back, and goes
back to shared. The statement runs in autocommit, so the lock is released when it ends. An app that then reads the
header, or calls `MigrationSet::progress`, does so in a new read: another connection could write between the two.

**Decision**: the writable open reads page 1 and the header values (`application_id`, `user_version`, journal format,
whether the schema has objects) **in one deferred read transaction**, after the key and provider are applied. The
rollback, if any, happens when that transaction takes its shared lock, so the header is exactly the one the rollback
restored, and no connection can write until the transaction ends. `Opened` gains that `Header`, and
`Header::standing(&set)` classifies it as `inspect` does, with the runner's one classification. Opening returns
`repaired: true` when it rolled back, as today.

This is spec D1 option B with no new call: `open` with `Repair::AllowIfKeyCheckMatches` is the shared path. The app
inspects, sees `NeedsRepair(RollbackJournal)`, opens with repair allowed, reads `opened.header.standing(&SET)`, and
refuses by dropping the library. To be pinned by a test that makes a hot journal at each standing and checks the
header against the committed state (`tests/refusals.rs`, rows L13 and L29).

**Alternatives**: a new function `open_and_classify(…, &set)` that refuses inside the package (two ways to open; the
refusal policy, which standings an app accepts, is the app's); reading the header after `open` returns (another
connection can write in between).

## R2: What refusing after a rollback leaves on disk

**Finding** (read): a hot rollback journal exists only for a database in rollback journal format; its rollback
restores the last committed pages, re-encrypted by SQLCipher with new IVs, so the file's bytes change but not its
committed content (kora P19). Closing a connection to a database in rollback format writes nothing. A database in
write-ahead-log format beside a stray rollback journal is row L27's case, which the read-only check already reports
without changing anything.

**Decision**: the format says that the rollback is the one change a refusal after `open` with repair may leave, and
that the result reports it (`repaired`). A library refused this way reads exactly as its last commit. Tested by
comparing the refused library's header and schema through SQLite with the committed state, not its bytes.

## R3: Busy in the runner (spec D2)

**Finding** (read): the runner waits on locks through `with_lock_wait` (the app's busy timeout, or 5 seconds), then
SQLite returns `SQLITE_BUSY` from beginning a step's immediate transaction, from a statement inside it, or from the
header read in `progress`. Today these arrive as `StoreError::StepFailed { cause }` or `StoreError::Database(e)`.
`SQLITE_LOCKED` (a table locked by another statement on a shared cache) is mapped to busy by opening already.

**Decision**: every SQLite result whose primary code is `SQLITE_BUSY` (5) or `SQLITE_LOCKED` (6), with any extended
code (`BUSY_RECOVERY`, `BUSY_SNAPSHOT`, `BUSY_TIMEOUT`, `LOCKED_SHAREDCACHE`, `LOCKED_VTAB`), becomes
`StoreError::Busy`. When it happens while running or committing a step, it names the step; the database is then as
it was after the step before, since each step is one transaction. While taking the write lock, before the runner has
read which step is next, and in `progress`, it names none (plan Revision 2). The lock wait rule is unchanged.

## R4: The shape of SQLite failures (spec D3)

**Finding** (read): `OpenError::Database(i32)` already carries SQLite's extended code alone; `outcome::code` maps a
non-SQLite `rusqlite::Error` to `SQLITE_ERROR`. `StoreError::StepFailed` and `StoreError::Database` carry
`rusqlite::Error`, whose `Debug` form can include SQL text (`SqlInputError`), column names and values read
(`FromSqlConversionFailure`, `InvalidColumnType`). `impl From<rusqlite::Error> for StoreError` is public.

**Decision**: one type, `SqliteFailure`, carries the extended code and gives a category. It replaces `rusqlite::Error`
in `StoreError` and `i32` in `OpenError::Database`. Its `Debug` and `Display` show the category and the code number
only. The public `From<rusqlite::Error>` goes; the conversion stays inside the crate. Categories, by primary code:

| Category | Primary codes |
| --- | --- |
| `ReadOnly` | `SQLITE_READONLY` (8), `SQLITE_PERM` (3) |
| `OutOfSpace` | `SQLITE_FULL` (13) |
| `Damaged` | `SQLITE_CORRUPT` (11), `SQLITE_NOTADB` (26) |
| `Io` | `SQLITE_IOERR` (10), `SQLITE_CANTOPEN` (14) |
| `Other` | everything else, including a non-SQLite error, which carries `SQLITE_ERROR` (1) as today |

Busy codes never reach a category: they are `Busy` (R3) or, in opening, `OpenError::Busy`. `ReadOnly` covers
`SQLITE_READONLY_ROLLBACK` and its kind only where opening hasn't already turned them into "needs repair".

**Alternatives**: a category method next to `rusqlite::Error` (D3 option B, not chosen: SQL text stays in the debug
form); the code alone (option A, not chosen: every app maps codes again).

## R5: The lease's mechanism (spec D4)

**Finding** (verified with Rust 1.91 on macOS): `std::fs::File::lock`, `lock_shared`, `try_lock` and
`try_lock_shared` are stable since Rust 1.89, inside the workspace's oldest supported Rust (1.91), so no dependency is
needed. They are `flock` on Linux and macOS and `LockFileEx` on Windows. A probe showed: an exclusive lock on one handle
makes `try_lock_shared` on a second handle **in the same process** return `WouldBlock`; two shared locks coexist; a
shared lock makes `try_lock` return `WouldBlock`. These locks belong to the open file, so the system releases them when
the process ends for any reason. They are separate from the `fcntl` locks SQLite takes on the database, and the lease
never opens a file SQLite uses, so taking or dropping it can't release SQLite's locks (spec 010, research R11).

**Decisions**:

- **The file**: `<database file name>.lease`, such as `library.db.lease`, in the library's folder. Not `.lock`:
  SQLite's `unix-dotfile` VFS uses `<database>.lock`. Created empty if missing, never truncated or written, with
  owner-only permissions on Unix. The folder must exist; taking the lease never creates it (FR-015), and a missing
  folder is `LeaseError::File(NotFound)`. Never removed by the package (FR-014).
- **Waiting**: `std` has no timed lock, so taking the lease tries, then retries with short sleeps (starting at 1 ms,
  doubling to at most 50 ms) until the app's limit, then returns `LeaseError::Busy`. A limit of zero tries once
  (FR-012).
- **A replaced file**: on Unix, after the lock is taken, the lease compares the open file's device and inode with the
  path's; if the path now names another file or none, it lets go and tries again within the limit, so a lease is only
  ever held on the file at the path. On Windows the file is opened without delete sharing, so it can't be removed or
  renamed while open.
- **Removal while held**: on Unix a lease already held can't notice its file being removed or replaced, and a later
  taker would lock the new file. So nothing may remove the lease's file, or the library's folder, while any process
  may hold it. An app's reset removes the library's files and its own, and leaves the lease's file; if it must remove
  the folder, it does so only while it holds the lease exclusively and no other process of the app can run.
- **Reading it while held, on Windows** (found by CI's Store on Windows job, run 52898019820): Windows file locks are
  mandatory, so while the lease is held exclusively, reading the lease's file fails with error 33 ("another process
  has locked a portion of the file"). The file is always empty, so nothing needs to read it; the store never does.
  Anything that reads every file in a library's folder, such as `kafkade-testkit`'s scan for shared checks C1 and C2,
  gets that error on Windows if it runs while the lease is held exclusively. Decided by the maintainer in #59 on
  2027-01-01: option B, no change to the scan; a tool that reads every file in the folder runs without the lease held,
  as the conventions say.
- **No upgrade**: a shared holder that needs the lease exclusively drops it and takes it again; `flock`'s in-place
  conversion isn't atomic, so the interface doesn't offer it.
- **One device**: file locks don't hold across machines on network or synced folders; the documentation says the
  lease is for processes on one device (spec edge cases).

**Open on a device**: iOS ends a suspended app that holds a file lock on a file in an **app group** container
(`0xdead10cc`). An app whose library lives in a shared container must release a shared lease before it is suspended;
one whose library is in its own container isn't affected. Stated in the conventions; not tested here (no device runs
until #57).

**Alternatives**: locking the folder (not possible on Windows); a lock held through SQLite (it would hold the
database's own locks and block readers); a dependency such as `fs4` (not needed since Rust 1.89).

## R6: Asking whether a Keychain item exists without a prompt (spec FR-018)

**Finding** (read): `SystemKeychain.probe` already asks for an item's attributes only, with an `LAContext` whose
`interactionNotAllowed` is set, so it never prompts and never reads the bytes; `read` uses it to tell "missing" from
"no longer usable" (spec 007, research R4). Its results are `errSecSuccess` (there, including an item that needs Face
ID or whose enrolment changed), `errSecItemNotFound`, and `errSecInteractionNotAllowed` when the device's state stops
the query.

**Decision**: a public `exists(_:)` on `KeychainStore` returns `ExistsResult`: `.exists`, `.missing`,
`.notAvailableNow` or `.failed(OSStatus)`, from that probe. Pinned in the hosted Simulator tests with an item of each
`FaceID` and `Availability`.

## R7: Listing an app's items (spec FR-019)

**Finding** (read, Apple's documentation): `SecItemCopyMatching` with `kSecMatchLimitAll` and `kSecReturnAttributes`,
and no `kSecReturnData`, returns every matching item's attributes without reading data, so no item needs
authentication; `errSecItemNotFound` means none.

**Decision**: `list(service:accessGroup:)` queries the data protection Keychain for generic passwords with that
service and access group, never synchronizable, with the same no-prompt context as R6, and returns the names
(`kSecAttrAccount`), sorted, as `ListResult.listed([String])`; none is `.listed([])`. `errSecInteractionNotAllowed` is
`.notAvailableNow`. An item whose name isn't a string makes the whole result `.failed(errSecDecode)`, so a list is
complete or a failure, never silently short.

**Open on a device**: whether a locked iPhone leaves "while unlocked" items out of the list instead of failing can't be
tested in the Simulator. The documentation says to list while the device is unlocked, as a reset the person confirms
is, and to treat a list as complete only then. Checked with the device run (#57).

## R8: Removing an app's items (spec D5)

**Finding** (read): `delete(_:)` finds an item by service, name and access group only (`SystemKeychain.query`); the
availability and Face ID setting in a `KeychainItem` don't take part.

**Decision**: no new call. An app lists, then deletes each name with a `KeychainItem` for it; the documentation says
which fields a delete matches. Removing a missing item stays `.deleted`.

## R9: The test double and the protocol

**Finding** (read): `KeychainStore` is a protocol with three requirements; `KafkadeTestSupport.KeychainDouble`
implements it with `failNext…` controls, and `KeychainConformance.problems` checks a store against the rules. rook
has its own `KeychainStore` double.

**Decision**: `exists` and `list` become protocol requirements with no default, since no default could be honest. The
double implements them over its stored items, with `failNextExists(with:)` and `failNextList(with:)`; an item made
unusable by `simulateEnrolmentChange()` still exists, as on a device. `KeychainConformance` gains checks: exists after
save, missing after delete, listed under its own group and not another's. An app's own conformers must add the two
calls; "Using a release" says so.

## R10: The release

**Finding** (read): `StoreError`'s variants change shape, `OpenError::Database` changes type, `Opened` gains a field,
and `KeychainStore` gains requirements: each breaks some caller.

**Decision**: one minor release that breaks callers, `v0.4.0`, as [conventions](../../docs/conventions.md#releases)
describe for 0.x. `Opened` becomes `#[non_exhaustive]` so later fields don't break again. The release pull request
dates `CHANGELOG.md` and adds the `security/affected.json` entry; this feature adds the `Unreleased` entries and "Using
a release" text.
