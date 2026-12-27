# Contract: additions to the vault format

D1 and D3 add to [the vault format](../../../docs/vault-format.md). The maintainer approved both on 2026-12-27; this is
the exact wording proposed, for the maintainer to read before it goes into the format as the first task. Once there,
the format is the contract and this file is only history.

## In "Local library"

After the key check's layout, add:

> It is a file beside the database, named after the database's file with `.kchk` added, such as `library.db.kchk`.
> The database's journal files are SQLite's own: `-journal`, `-wal` and `-shm` added to the same name.

## In "Records that must be refused", a new section "Local library"

> Each row is a test that builds the case from made-up data, and checks the exact result and that no file changed
> unless the row says so. There are no committed library files: SQLCipher salts every file at random.

| Id | What is wrong | Result |
| --- | --- | --- |
| L1 | The database code isn't SQLCipher, or this build can't give it a key | Unsafe database code, before any file is touched |
| L2 | SQLCipher older than the minimum | The same |
| L3 | A crypto provider other than the one the app names | The same |
| L4 | No database at the path, even with a key check or journal beside it | Not found, nothing created |
| L5 | An empty file | Not an encrypted library |
| L6 | An unencrypted SQLite database | Not an encrypted library |
| L7 | A wrong key, and a key check that doesn't match it | Probably the wrong key |
| L8 | Page 1 changed by one bit, and a key check that matches | Probably damaged |
| L9 | A database that doesn't open, and a key check that is missing, unreadable or newer | Wrong key or damage, unknown |
| L10 | A database that opens, and a key check that is missing, unreadable or doesn't match | Open, and say the key check needs repair |
| L11 | A database that opens, and a newer key check | Open, and leave the key check alone |
| L12 | A journal that must be rolled back or recovered before the database can be read | Needs repair |
| L13 | The same, with repair allowed and a key check that matches | Open, repaired |
| L14 | The same, with repair allowed and a key check that is missing or doesn't match | Needs repair, nothing repaired |
| L15 | Another connection holds the database | Busy |
| L16 | Creating where the database, a journal file or the key check exists | Refused |
| L17 | Repairing a newer key check | Refused, left alone |
| L18 | Repairing a key check that already matches | Refused |

L13 is the one row where files change: that is the repair.
