# Contract: additions to the vault format

Spec FR-005 and FR-014 add the lease's file, what opening after a rollback may change, and eight rows to
[the vault format](../../../docs/vault-format.md#local-library). This is the exact wording proposed, for the maintainer
to approve before it goes into the format as the first task. Once there, the format is the contract and this file is
only history. No byte of any saved format changes.

## In "Local library", after the paragraph on leftovers

> Beside them, `.lease` added to the database's name, such as `library.db.lease`, is the **lease's file**: an empty
> file whose system lock lets one process on the device at a time decide about the library. It is neither a library
> file nor a leftover. The store never removes it, and never reads a library through it.

## In "Local library", replacing the last two sentences of "Inspecting" (from "Inspecting and opening rely on …")

> Inspecting and opening rely on the app serializing its launch: nothing else, in any process or connection, writes to
> the library, checkpoints or recovers it, changes its journal format, or creates or removes its journal files during
> the call. **An app serializes it by holding the library's lease**: exclusively while it inspects, creates, repairs or
> removes the library, and shared while it has the library open. Taking the lease needs no key, so a Protected app
> holds it before unlocking. The lease holds between processes on one device, not across devices. Neither inspecting
> nor opening opens the database file except through SQLite, so a connection the app already holds keeps its locks.

## In "Local library", a new paragraph after "Inspecting"

> **Opening after a rollback.** Opening reports the database's header, read together with the key's proof and after any
> repair, so it is the header the repair restored. An app that inspected a library whose rollback journal must be rolled
> back, and that can only tell whether it accepts the library from that header, opens with repair allowed and
> decides then. If it refuses, the rollback is the only change, and opening said it was made: the library reads as its
> last commit, though its bytes differ. With a key check that doesn't match, nothing is rolled back.

## In the "Local library" refusal rows, after L28

| Id | What is wrong | Result |
| --- | --- | --- |
| L29 | Opening with repair allowed and a matching key check, a library whose rollback journal must be rolled back and whose restored header is newer than the app's set, another set's, or unmarked | Open, repaired, with that header; the app refuses. The rollback is the only change, and the library reads as its last commit |
| L30 | Opening any library, with or without a repair | The header reported is the one read together with the key's proof, after any repair |
| L31 | Migrating, or asking how far a library has migrated, while another connection holds a lock past the wait | Busy, naming the step if one had started; no step applied |
| L32 | Taking a library's lease exclusively while another holder, in this process or another, has it either way | Busy once the app's wait runs out; nothing changes |
| L33 | Taking the lease shared while others hold it shared | Every one holds it |
| L34 | A process holding the lease is killed | The lease is free; nothing to clean up |
| L35 | The lease's file beside a library, or alone | Not a library file and not a leftover: inspecting doesn't report it, creating doesn't refuse it, and nothing in the store removes it |
| L36 | Taking the lease where the library's folder doesn't exist | Refused; nothing is created |

## Replacing "L13 is the one row where files change: that is the repair."

> L13 and L29 are the rows where files change: that is the repair. Taking the lease may create the lease's file and
> nothing else.
