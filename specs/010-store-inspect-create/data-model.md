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

A leftover is exactly the database's file name, a prefix, exactly 16 lowercase hexadecimal digits, and, for a
creation leftover only, an optional `-journal`; the name is matched as bytes, not converted. Any other name, such as
`library.db.creating-archive`, is not a leftover: never reported as one, never removed
([R12](research.md#r12-two-creations-at-one-path)).

## Inspection

| Part | Values | Rule |
| --- | --- | --- |
| Present | one yes or no for each name above | present if the name exists as anything, a link included; never followed |
| Key check | absent, or matches, needs repair, unsupported | as opening reports it; "needs repair" covers doesn't match, and a key check that is present but isn't a readable file ([R13](research.md#r13-links-and-other-non-files-at-a-librarys-paths)); absent only when nothing has the name |
| Database | absent; not a file; not encrypted; doesn't open; needs repair; readable | see below |

### Database states

| State | When | Carries |
| --- | --- | --- |
| Absent | nothing has the database's name, whatever else is there | — |
| Not a file | the name is a link, a folder or anything but a regular file; nothing is read through it | — |
| Not encrypted | empty (from its size), or an unencrypted SQLite database (a keyless SQLite read, [R11](research.md#r11-opening-the-database-file-outside-sqlite)); rows L5, L6 | — |
| Doesn't open | page 1 doesn't decrypt with the key | the key check table's answer: probably the wrong key, probably damaged, or unknown |
| Needs repair | a hot rollback journal, or a log without its index (an index of zeros is read, not repaired) | the reason: rollback journal, or log index |
| Readable | the read in [research R1](research.md#r1-how-to-read-a-library-without-changing-any-file) succeeded | header |

**Header**: `application_id` and `user_version` as unsigned 32-bit numbers, the journal format (rollback or
write-ahead log, [R2](research.md#r2-reading-the-journal-format)), and whether the schema has objects. The three
database values come from one read transaction, through the runner's own header read
([R7](research.md#r7-where-a-library-stands-against-a-migration-set-without-a-writable-connection)).

**Precondition**: a report is exact only while nothing else, in any process or connection, writes to the library, checkpoints or recovers it, changes its journal format, or creates or removes its journal files during the call, and the files are unchanged only with no connection to
the library open in the same process ([R1](research.md#r1-how-to-read-a-library-without-changing-any-file), [R4](research.md#r4-a-connection-held-open-by-the-same-process)).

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

**Key reuse rule** (spec D2): reuse a key saved before an interrupted creation exactly when a fresh inspection, made
after the creation returned, finds no library file present. Leftovers don't count. A `CreateError` alone never
decides it.

## Creation

```text
check set and step ─▶ check database code ─▶ refuse if any library file ─▶ remove leftovers
  ─▶ make temporary database ─▶ migrate it to the step ─▶ close and sync
  ─▶ link into place  ══ published ══▶ remove temporary name, sync folder
  ─▶ write key check (temporary file, rename) ══ key check written ══▶ sync folder ─▶ open
```

Stages are about what **this call** did, not about what else may be at the path.

| Stops or fails | At the path afterwards | Result |
| --- | --- | --- |
| Refused because a library file is there | what was there, unchanged | nothing created by this call (`AlreadyExists`) |
| Before the link | no library file made by this call; only leftovers | nothing created by this call (or the step that failed) |
| After the link, before the key check's rename | the library, at the creation step, no key check | published without key check |
| After the key check's rename | the library and its key check | published with key check |
| Never | the library and its key check, open | the library |

Rules: the creation step is 1 to the set's last; the set passes `check`. A link that finds the path taken is
"already exists", nothing published by this call. An error reading whether a library file is there, other than "not
found", stops creating; it is never taken as absence. Apps serialize creating at one path
([R12](research.md#r12-two-creations-at-one-path)).
