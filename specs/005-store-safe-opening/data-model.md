# Data model: Safe opening of an encrypted library in kafkade-store

No new saved format beyond the key check's file name (D1). The key check's bytes are the format's, made by
`kafkade-crypt`.

## The library's files

For a database at `<dir>/<name>`:

| File | Written by | Meaning |
| --- | --- | --- |
| `<name>` | SQLCipher | The encrypted database: SQLCipher 4, default settings, raw 32-byte key |
| `<name>-journal` | SQLite | Rollback journal, while writing in that mode |
| `<name>-wal`, `<name>-shm` | SQLite | Write-ahead log and its index, in that mode |
| `<name>.kchk` | This package | The key check, 53 bytes at version 0 ([format](../../docs/vault-format.md#local-library)) |
| `<name>.creating-<16 hex>` | This package, during `create` only | A database being made; never opened; removed by the next `create` |
| `<name>.kchk.tmp-<16 hex>` | This package, while writing a key check | Renamed over `<name>.kchk`; a leftover is removed by the next write |

The journal mode is the app's choice. A library is "present" when `<name>` exists.

## What opening decides

Inputs: whether `<name>` exists; its first 16 bytes; whether `-journal` or `-wal` exists, which chooses the
read-only mode (plan Revision 1); whether page 1 reads with the key; the key check's state; any
"must write first" answer from SQLite.

```text
SQLCipher missing, too old, wrong provider       -> UnsafeEngine        (before any file)
<name> missing                                   -> NotFound
<name> empty, or plain SQLite header             -> NotEncrypted
SQLite must write before reading (SQLITE_READONLY_ROLLBACK, _RECOVERY, _CANTINIT, SQLITE_CANTOPEN with a -wal,
or on Windows a -wal without a -shm, decided before SQLite opens anything: plan Revision 2)
    repair allowed and key check Matches         -> repair, then continue as "opens" with repaired = true
    otherwise                                    -> NeedsRepair
another connection holds it                      -> Busy
page 1 reads:
    key check Matches                            -> Opened, Matches
    key check Missing, Unreadable, DoesntMatch   -> Opened, NeedsRepair
    key check Unsupported                        -> Opened, Unsupported
page 1 doesn't read (SQLITE_NOTADB):
    key check Matches                            -> ProbablyDamaged
    key check DoesntMatch                        -> ProbablyWrongKey
    key check Missing, Unreadable, Unsupported   -> WrongKeyOrDamaged
```

The key check's state is `kafkade-crypt`'s `KeyCheckResult` (`Matches`, `DoesntMatch`, `Unreadable`, `Unsupported`),
plus `Missing` when `<name>.kchk` doesn't exist. Only "opens" moves on to the writable connection.

## Creating

```text
any of <name>, -journal, -wal, -shm, .kchk exists  -> AlreadyExists
SQLCipher checks fail                               -> UnsafeEngine
otherwise: .creating- file -> hard link to <name> -> .kchk -> open
```

An interruption leaves one of: nothing (before the link), a library without a key check (after the link), or a
complete library. The first opens as `NotFound`, the second as `Opened, NeedsRepair`.

## Validation

- The key is `kafkade-crypt`'s `DatabaseKey`: always 32 bytes, wiped on drop. The raw-key text built from it lives in
  wiping memory and is dropped right after `sqlite3_key_v2` returns.
- The minimum SQLCipher version is a constant in the package, `4.21.0` at first, raised only in a release (D2).
- A repaired key check is written only if the key opens page 1 and the current key check is `Missing`,
  `Unreadable` or `DoesntMatch`.
