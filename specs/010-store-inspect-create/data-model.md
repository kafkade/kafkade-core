# Data model: inspecting and creating

Nothing here is saved: these are the values `kafkade-store` returns. The exact Rust shapes are in
[contracts/store.md](contracts/store.md). No byte of the database or key check changes.

## Library paths

Built from the database's path. A path without a file name names no library.

| Name | Path | Kind |
| --- | --- | --- |
| Database | the path itself, such as `library.db` | library file |
| Rollback journal | `library.db-journal` | library file |
| Log | `library.db-wal` | library file |
| Log index | `library.db-shm` | library file |
| Key check | `library.db.kchk` | library file |
| Database being created | `library.db.creating-` + 16 hex digits | leftover |
| Its journal | the same, + `-journal` | leftover |
| Key check being written | `library.db.kchk.tmp-` + 16 hex digits | leftover |

A name that starts with the database's name plus a leftover prefix is that leftover, whatever follows. A creation
leftover ending in `-journal` is the temporary database's journal.

## Inspection

| Part | Values | Rule |
| --- | --- | --- |
| Present | one yes or no for each name above | present if the name exists as anything, a link included; never followed |
| Key check | absent, or matches, needs repair, unsupported | as opening reports it; "needs repair" covers unreadable and doesn't match |
| Database | absent; not encrypted; doesn't open; needs repair; readable | see below |

### Database states

| State | When | Carries |
| --- | --- | --- |
| Absent | no database at the path, whatever else is there | — |
| Not encrypted | empty, or an unencrypted SQLite database (rows L5, L6) | — |
| Doesn't open | page 1 doesn't decrypt with the key | the key check table's answer: probably the wrong key, probably damaged, or unknown |
| Needs repair | a hot rollback journal, or a log whose index is missing or unusable | the reason: rollback journal, or log index |
| Readable | the read in [research R1](research.md#r1-how-to-read-a-library-without-changing-any-file) succeeded | header |

**Header**: `application_id` and `user_version` as unsigned 32-bit numbers, the journal format (rollback or
write-ahead log, [R2](research.md#r2-reading-the-journal-mode)), and whether the schema has objects.

**Standing against a migration set**, from the header ([R7](research.md#r7-where-a-library-stands-against-a-migration-set-without-a-writable-connection)):

| Header | Standing |
| --- | --- |
| no mark, version 0, no objects | not started |
| the set's mark, version 0 to last − 1 | part way, at that step (0: marked, no step applied yet) |
| the set's mark, version = last | complete |
| the set's mark, version > last | newer than the set |
| another mark | another set's |
| no mark, version 0, objects | unmarked but not empty |
| no mark, version > 0 | unmarked but numbered |

An invalid set gives the runner's `InvalidSet`.

**Key reuse rule** (spec D2): reuse a key saved before an interrupted creation exactly when no library file is
present. Leftovers don't count.

## Creation

```text
check set and step ─▶ check database code ─▶ refuse if any library file ─▶ remove leftovers
  ─▶ make temporary database ─▶ migrate it to the step ─▶ close and sync
  ─▶ link into place  ══ published ══▶ remove temporary name, sync folder
  ─▶ write key check (temporary file, rename) ══ key check written ══▶ sync folder ─▶ open
```

| Stops or fails | At the path afterwards | Result |
| --- | --- | --- |
| Before the link | no library file; only leftovers | nothing published (or the step that failed) |
| After the link, before the key check's rename | the library, at the creation step, no key check | published without key check |
| After the key check's rename | the library and its key check | published with key check |
| Never | the library and its key check, open | the library |

Rules: the creation step is 1 to the set's last; the set passes `check`. A link that finds the path taken is
"already exists", nothing published by this call.
