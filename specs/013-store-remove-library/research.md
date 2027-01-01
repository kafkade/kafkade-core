# Research: Remove a library, its leftovers and its lease's file safely

Each entry answers a question the [spec](spec.md) left to planning. Verified against this repository's code on
2027-01-01, as each entry says; the Windows behaviour is checked by CI's **Store on Windows** job during
implementation.

## R1: The order of removal, and what a stop leaves (FR-003)

**Finding** (from the vault format and `inspect.rs`): a library is there when any of its five library files is there.
Inspecting reads the database only through SQLite; with no database file it reports `Database::Absent` whatever else is
beside it (row L4: "No database at the path, even with a key check or journal beside it: not found, nothing created").
Creating is refused while the database, a journal file or the key check exists (row L16).

**Decision**: remove in this order, each with one call, syncing the folder where R3 says:

1. the database;
2. its write-ahead log, the log's index, and its rollback journal;
3. the key check;
4. the leftovers, exactly as `LibraryPaths::leftover` names them, through the existing `remove_leftovers`;
5. the lease's file (R2);
6. the folder, when asked and empty (R4).

**Rationale**: removing the database first means no later stop leaves anything that opens: from step 2 on, inspecting
reports the database absent. While any of steps 2 and 3 is undone, a library file remains, so creating is refused
(L16) and the app sees some library files in `present`, which is its cue to remove again. Leftovers are never a
library, so their place only has to come before the lease's file. Removing again repeats the same steps, skipping names
already gone, so it always finishes.

**Alternatives**: journals first (a stop would leave a database without its hot journal, which may open in an
inconsistent state); the key check first (a stop would leave a database that opens and says its key check needs
repair, the opposite of removing).

## R2: Removing the lease's file without two holders (FR-004, FR-005)

**Finding** (from `lease.rs`, spec 011 research R5): on Linux and macOS, once a lease holds a lock it checks that the
path still names the file it locked (device and inode), and otherwise lets go and tries again. So a process that
opened the old file before it was removed, and locks it after, never keeps that lease. On Windows the lease's file is
opened with read and write sharing but without delete sharing, so it can't be removed while anyone has it open; the
test `the_file_cant_be_removed_while_held` shows it.

**Decision**:

- **Linux and macOS**: while still holding the lease, check that the path still names the held file (the same check
  as taking it), remove the lease's file, sync the folder, remove the folder if asked (R4), and only then let go.
  While the remover still holds the old file, a process that takes the lease at the path creates a new file and gets
  a lease on it; by then every library file is already gone (R1), so it finds nothing to decide about, and the folder
  is kept because it isn't empty.
- **Windows**: let go of the lease (close the file), then remove the lease's file. If another process opened it in
  between, removing fails with a sharing violation: that process has it, the file stays, and the result says the
  lease's file was kept. Nothing else remains to remove, so nothing is left half done.
- If the path doesn't name the held file (something broke the rule and replaced it), the store doesn't remove it and
  reports it kept.

**Rationale**: on Linux and macOS, removing the file while holding the lock is what the existing re-check was built
for; doing nothing after it but the folder is what keeps two holders from ever both deciding. On Windows, the system
itself refuses to remove a file someone holds, which is exactly the rule.

**Found in CI** (2027-01-01, `main` after #68, run 53207417006): on Windows, while one process removes the lease's
file, another opening it can fail with a sharing violation (32), or while it is being deleted (303), which the
standard library reports as `Uncategorized`. Row L43's waiting process got `LeaseError::File(Uncategorized)` once.
Taking a lease now treats those failures, and a lock violation (33), as another holder for now: it waits and tries
again until its limit, then reports busy. With that fixed, the next run (53210665186, on #69) showed the other side:
opening a file while it or its folder is being deleted fails as "access denied" (5, `PermissionDenied`) until the
deletion ends. Taking a lease on Windows now also waits on `PermissionDenied`; once the folder is gone it reports
`NotFound`, and a denial that lasts the whole wait is reported as `PermissionDenied`, as before. Linux and macOS never
return any of these while a file is being removed.

**Alternatives**: removing the lease's file after letting go on Linux and macOS too (a process could take a lease on
it in between and then lose its file: the case the format forbids); marking the file for deletion on close on Windows
(needs delete sharing, which would let others remove a held lease's file).

## R3: Making the removal survive a power loss (FR-008)

**Finding** (`files.rs`): `sync_folder` opens a folder and syncs it on Linux and macOS, which makes a name's removal
durable; on Windows a folder can't be opened that way with the standard library, and creating already relies on
NTFS's own journal for renames there.

**Decision**: sync the library's folder after step 4 and again after step 5, and the folder's parent after step 6.
Report success only after the last sync. On Windows, the same as creating: no folder sync, relying on the file
system's journal; the plan's verification says so.

**Rationale**: one sync per group of removals, before the lease's file goes, means a library can't come back after a
power loss once its lease's file is gone; the extra sync after the lease's file makes the report true.

## R4: Removing the folder only when empty (FR-007, D1 A)

**Finding**: `std::fs::remove_dir` removes only an empty folder and fails otherwise (`DirectoryNotEmpty` on Linux,
macOS and Windows), and removes nothing it points to if the path is a link; it fails instead.

**Decision**: when asked, after the lease's file, call `remove_dir` on the library's folder once. Success is "folder
removed"; `DirectoryNotEmpty`, or any other failure, is "folder kept", with the reason's category, and is not an
error: the library is already gone. Never list and remove the folder's other names.

**Rationale**: the system's own check is atomic; listing first would race with a process that just made its lease's
file.

**Found while implementing** (T016, 2027-01-01): on macOS, creating a file in a folder that is being removed at that
moment fails with `EINVAL`, not `ENOENT`. A process taking the lease while the folder went got
`LeaseError::File(InvalidInput)`, about once in 300 runs of L43, instead of the `NotFound` row L36 gives for a missing
folder. Taking the lease now reports `NotFound` whenever opening its file fails and the folder is gone, whatever the
system said. No design change: L43 already promised "refused because the folder is gone".

## R5: Names that are links, folders or not removable (FR-009, edge cases)

**Finding**: `std::fs::remove_file` removes a symbolic link itself, never its target, on Linux and macOS; on Windows
it removes a file link, and fails on a folder link. On a folder it fails (`IsADirectory` on Linux, `PermissionDenied`
on macOS and Windows).

**Decision**: each store name is removed with `remove_file`, after `symlink_metadata` says it is there, without
following links. A name that is a folder, or any name that fails to remove, stops the removal there: the store
removes nothing after it, and reports which kind of name stopped it and the failure's `io::ErrorKind`. On Windows a
sharing violation (OS errors 32 and 33) is reported as `ResourceBusy`, whatever the standard library maps it to.

**Rationale**: stopping keeps R1's order, so removing again after the cause is fixed finishes; the kind of name and
the error kind say what happened without a path.

## R6: How the removal knows the lease is exclusive and for its path (FR-002, D2 A)

**Finding**: `Lease` holds only its `File`; it doesn't record its path or mode.

**Decision**: `Lease` records the database's path and its mode, privately. The removal takes the `Lease` by value and
takes its path from it, so a lease for another path can't be given; a shared lease is refused with
`RemoveError::NotExclusive` before anything changes, and is dropped. `Lease`'s `Debug` stays `"Lease"`, without the
path.

**Rationale**: taking the path from the lease makes the spec's "lease for another path" impossible to write rather
than a runtime refusal (FR-002 holds by construction); by value means the caller can't keep using a lease whose file
is gone.

**Alternatives**: a separate `ExclusiveLease` type (breaks every caller of `Lease::exclusive`); the path as an argument
checked against the lease (a refusal the type can avoid).

## R7: Testing a stop at every step, and other processes during removal (SC-002, SC-003)

**Finding** (`create.rs`, `files.rs`): creating marks its steps with `stop_point`, which in unit tests is both a
`kafkade_testkit::interrupt::point`, where an `Interruption` can kill the process, and an injected failure. The lease's
tests use `kafkade_testkit::child` for other processes, and `between_open_and_lock` to act between opening and
locking.

**Decision**:

- Removal marks a stop point after each step of R1. A kill test (`Interruption`, one run per point) checks after each
  that nothing opens, that creating is refused while a library file remains, and that one more removal leaves none of
  the store's names. An injection test checks that a failure at each point reports that kind of name.
- Concurrency tests with `kafkade_testkit::child`: a child waiting for the lease during removal ends busy, refused
  (folder gone), or holding the lease on the file at the path (checked by device and inode on Linux and macOS); a child
  holding the lease shared makes the removal impossible to start (the exclusive take is busy). A unit test uses
  `between_open_and_lock` to open the old lease's file before removal and lock it after, and checks the take tries
  again.

## R8: What else changes

**Decision**: no new dependency and no `unsafe` (Windows error codes are read with `io::Error::raw_os_error`). The
change adds to the public interface and breaks nothing, so the release is the maintainer's to number; before 1.0 that
is a patch (conventions, "Releases"). Swift doesn't change: apps reach the store through their own bindings.
