# Contract: `kafkade-store`'s removal

The public interface this feature adds, for the plan's review. Names may change in implementation; behaviour may not.
Types are in [data-model.md](../data-model.md); why each works as it does is in [research.md](../research.md).

## `kafkade_store::remove`

```rust
pub fn remove(lease: Lease, folder: FolderChoice) -> Result<Removed, RemoveError>;
```

- Takes the library's path from `lease`, so it can't remove another path than the one held (FR-002, R6).
- Refuses a shared `lease` with `RemoveError::NotExclusive` before touching anything.
- Removes, in this order, whichever are there: the database; its log, the log's index and its journal; the key check;
  the leftovers; then the lease's file; then, with `FolderChoice::RemoveIfEmpty`, the folder if empty (R1, R2, R4).
- Never removes any other name, never follows a link, never opens a database, needs no key (FR-001, FR-009, FR-010).
- Syncs the folder after the leftovers and after the lease's file, and the parent after the folder, on Linux and
  macOS; returns `Ok` only after the last sync (FR-008, R3).
- On Linux and macOS it removes the lease's file while still holding the lease, and lets go last. On Windows it lets
  go, then removes the lease's file; if another process has opened it meanwhile, `lease_file` is `Kept` (R2).
- Stops at the first name it can't remove, with `RemoveError::Stopped { at, cause }`; names before it are gone, none
  after it is touched, and the lease is released. Calling it again with a new exclusive lease continues (FR-003,
  FR-006).
- Logs nothing. No error or result holds a path, a name's text or anything read from a file (FR-015).

### Calling it

```rust
let lease = Lease::exclusive(&db, wait)?;      // waits for every other holder, shared or not
// close this process's connections to the library, and forget its key if the app's reset does that
// remove the app's own files beside the library, by exact name
let removed = kafkade_store::remove(lease, FolderChoice::RemoveIfEmpty)?;
```

## `FolderChoice`, `Removed`, `RemoveError`, `RemovedName`

As [data-model.md](../data-model.md) lists them. `Removed` and `RemoveError` implement `Debug` and `Display` without
paths; `RemoveError` implements `std::error::Error`.

## `Lease` (changed)

- Remembers, privately, the database path and whether it is exclusive, for `remove`. No public method changes, and
  `Debug` still prints only `Lease`.
- Its documentation drops "Nothing may remove the lease's file, nor the library's folder, while another process may
  hold it" in favour of: "Only `remove` removes the lease's file, under this lease held exclusively."

## Unchanged

`create`, `open`, `inspect`, `present`, `folder`, `LibraryPaths`, `Lease::exclusive` and `Lease::shared` behave as
before, and rows L1 to L34 and L36 to L38 keep their results.
