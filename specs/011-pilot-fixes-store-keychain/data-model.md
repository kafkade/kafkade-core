# Data model: the pilots' shared cases M1 to M5

No saved byte changes. These are the values the packages return, and the states the lease goes through. The exact
interface is in [contracts/store.md](contracts/store.md) and [contracts/keychain.md](contracts/keychain.md).

## Opened (changed)

| Field | Meaning | Rule |
| --- | --- | --- |
| `library` | The open, writable library | Unchanged |
| `key_check` | The key check's state | Unchanged |
| `repaired` | A journal was rolled back or recovered in this open | Unchanged; with a rollback journal, only when the key check matched |
| `header` (new) | `application_id`, `user_version`, journal format, whether the schema has objects | Read in one read transaction with the key's proof, after any rollback (R1). `header.standing(&set)` gives the runner's classification |

How an app reads a library behind a hot rollback journal:

| Inspection | Key check | Open with repair allowed | Standing from `opened.header` | App |
| --- | --- | --- | --- | --- |
| `NeedsRepair(RollbackJournal)` | Matches | `Opened`, `repaired: true` | `NotStarted`, `PartWay`, `Complete` | Accepts, migrates |
| `NeedsRepair(RollbackJournal)` | Matches | `Opened`, `repaired: true` | `Newer`, `AnotherSet`, `UnmarkedNotEmpty`, `UnmarkedNumbered` | Refuses, says the journal was rolled back (L29) |
| `NeedsRepair(RollbackJournal)` | Missing, doesn't match, newer | `OpenError::NeedsRepair`, nothing rolled back | none | As today (L14) |

## SqliteFailure and ErrorCategory (new)

| Field | Meaning |
| --- | --- |
| code | SQLite's extended result code; `SQLITE_ERROR` (1) for a failure that didn't come from SQLite |
| category | From the primary code, by [research R4](research.md#r4-the-shape-of-sqlite-failures-spec-d3)'s table |

Never constructed from a busy code: those are `StoreError::Busy` or `OpenError::Busy`.

## StoreError (changed)

| Variant | When | Library afterwards |
| --- | --- | --- |
| `Busy { at: None }` | A lock held past the wait while taking the write lock, before any step began, or while reading the header | Unchanged |
| `Busy { at: Some(step) }` | A lock held past the wait while running or committing `step` | As after the step before |
| `StepFailed { at, cause }` | `step` failed for a reason other than busy | As after the step before |
| `Database(failure)` | Reading or writing failed outside a step, other than busy | Unchanged |
| The other variants | As in `v0.3.0` | As in `v0.3.0` |

## Lease (new)

| State | How it starts | How it ends | Others asking |
| --- | --- | --- | --- |
| Not held | Default | | Exclusive and shared both succeed |
| Held shared | `Lease::shared` | Drop, or the process ends | Shared succeeds; exclusive waits, then `Busy` |
| Held exclusively | `Lease::exclusive` | Drop, or the process ends | Both wait, then `Busy` |

- The lease's file is created empty on first use and never removed by the package.
- Changing between shared and exclusive is a drop followed by a new take; another process may take the lease in
  between.
- On Unix a lease is held only on the file at the path (device and inode compared after locking); on Windows the file
  can't be removed while open.

## Keychain results (new)

| Call | Result | Meaning |
| --- | --- | --- |
| `exists` | `.exists` | There, including an item that needs Face ID or whose enrolment changed |
| `exists` | `.missing` | No item with that service, name and access group |
| `exists`, `list` | `.notAvailableNow` | The device's state stops the question now; never read as missing |
| `exists`, `list` | `.failed(status)` | Any other status, or invalid input (`errSecParam`) |
| `list` | `.listed(names)` | Every name under the service and access group, sorted; `[]` when none |
