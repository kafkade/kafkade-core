# Data model: Remove a library, its leftovers and its lease's file safely

Nothing here is saved; these are the values the removal takes and returns. The files it removes are defined by the
[vault format](../../docs/vault-format.md#local-library). The interface is in [contracts/store.md](contracts/store.md).

## Lease (changed)

| Field | Meaning | Rule |
| --- | --- | --- |
| file | The open lease's file, holding the system lock | As today |
| database path | The database path the lease was taken for | Private; never in `Debug` or `Display` (R6) |
| mode | Exclusive or shared | Private; removal refuses shared (FR-002) |

## FolderChoice (new)

| Value | Meaning |
| --- | --- |
| Keep | Leave the library's folder, whatever is in it |
| RemoveIfEmpty | Remove the folder after the lease's file, only if it is then empty (D1 A, R4) |

## Removed (new)

What a removal did. `#[non_exhaustive]`.

| Field | Values | Meaning |
| --- | --- | --- |
| library | bool | Whether any of the library's files was there to remove; `false` is "there was no library" |
| lease_file | `LeaseFile`: `Removed`, `Kept` | Kept when another process took the lease (Windows), or the path no longer named the held file (R2) |
| folder | `FolderOutcome`: `Removed`, `Kept(io::ErrorKind)`, `NotAsked` | Kept with the reason, such as `DirectoryNotEmpty` (R4) |

## RemoveError (new)

Why a removal stopped or didn't start. `Clone`, `Copy`, `PartialEq`, `Eq`; `#[non_exhaustive]`. Carries no path.

| Variant | When | What is left |
| --- | --- | --- |
| NotExclusive | The lease given is shared | Nothing changed; the lease is dropped |
| Stopped { at, cause } | A name couldn't be removed; `at` is the kind of name (`RemovedName`), `cause` its `io::ErrorKind` (sharing violations on Windows are `ResourceBusy`) | Every name before it in R1's order is gone; nothing after it was touched; the lease is released |

## RemovedName (new)

The kind of name a removal stopped at: `Database`, `Log`, `LogIndex`, `Journal`, `KeyCheck`, `Leftover`, `LeaseFile`.
`#[non_exhaustive]`. The folder isn't here: not removing it is a result, not an error (R4).

## States of a library's folder during removal

R1's order, with what inspecting and creating see after a stop at each step:

| Stopped after | Database | Inspecting | Creating |
| --- | --- | --- | --- |
| Nothing removed | There | As before | Refused (L16) |
| Database | Absent | Some library files, no database (L4) | Refused while a journal file or the key check remains |
| Log, index, journal | Absent | Key check only, if there | Refused while the key check remains |
| Key check | Absent | None of the library's files | Allowed: leftovers are removed by creating |
| Leftovers | Absent | Nothing | Allowed |
| Lease's file | Absent | Nothing | Allowed (taking the lease makes it again) |
| Folder | Gone | Taking the lease is refused: no folder (L36) | The app makes the folder first |
