# Contract: additions to the vault format

Spec FR-016 to FR-018 and FR-022 add the library's file names, how a library is created and inspected, the key reuse rule, and
seven rows to [the vault format](../../../docs/vault-format.md#local-library). This is the exact wording proposed, for
the maintainer to approve before it goes into the format as the first task. Once there, the format is the contract and
this file is only history. No byte of any saved format changes.

## In "Local library", replacing the paragraph that starts "It is a file beside the database"

> It is a file beside the database, named after the database's file with `.kchk` added, such as `library.db.kchk`. The
> database's journal files are SQLite's own: `-journal`, `-wal` and `-shm` added to the same name. These five are the
> **library's files**: if any of them is there, a library is there.
>
> While working, the store uses two temporary names, each followed by 16 random hexadecimal digits: `.creating-` for a
> database being created, with its own `-journal`, and `.kchk.tmp-` for a key check being written, such as
> `library.db.creating-0123456789abcdef`. These **leftovers** are never a library. Creating removes the first kind, and
> writing a key check removes the second.

## In "Local library", after the key check table and its paragraph

> **Creating.** A new library is built and migrated under a temporary name, to the step the app names, and only then
> appears at its path, in one step, followed by its key check. A library at the path has always reached that step. If
> creating stops before then, only leftovers remain. If it stops after, the library is there and opening says whether
> its key check needs repair.
>
> **Inspecting.** An app can ask what is at a library's path without changing any file: which library files and
> leftovers are there, the key check's state, whether a journal must be repaired, and the database's
> `application_id`, `user_version` and journal format, rollback or write-ahead log.
>
> **Reusing a saved key.** An app may save a new key before creating, so that a library never exists without it. If
> creating stops, the app may reuse that key for the next attempt **exactly when inspecting finds none of the library's
> files**; leftovers don't count. Otherwise it opens or refuses, and never creates. Whether a saved key could belong to
> a library somewhere else, such as one restored from a backup or synced, is the app's rule.

## In "Records that must be refused", "Local library", after L20

| Id | What is wrong | Result |
| --- | --- | --- |
| L21 | Inspecting any state: no library, leftovers only, a library in either journal format with or without its log and index, a stray journal, each kind of leftover beside a library | Reported exactly; no file changed and none left behind |
| L22 | Inspecting a library whose journal must be rolled back, or whose log's index is missing or unusable | Needs repair, with the reason; no file changed |
| L23 | Creating, stopped before the library appears, at any step, including part way through the migrations | None of the library's files at the path; only leftovers, which the next creation removes |
| L24 | Creating, stopped after the library appears and before its key check is written | A library at the creation step that opens, and says its key check needs repair |
| L25 | Creating with a migration step that fails | The step is reported; nothing appears at the path |
| L26 | Creating with an invalid migration set, a step of 0, or a step past the set's last | Refused before any file is touched |
| L27 | Opening a library in write-ahead-log format with a stray rollback journal and no log | No file created or changed before opening decides; any result but "open" leaves every file as it was |

The sentence below the table, "L13 is the one row where files change: that is the repair", stays: L23 and L24 describe
what an interrupted creation leaves, not a change made by a refusal.
