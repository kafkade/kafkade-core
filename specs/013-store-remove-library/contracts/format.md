# Contract: the vault format's removal text and rows, as proposed

The change FR-012 asks for, worded for [docs/vault-format.md](../../../docs/vault-format.md#local-library). It goes
there first, once the maintainer approves this wording, and before any code. No saved byte changes; the format's
version doesn't change.

## "Local library": the lease's file

Replace:

> It is neither a library file nor a leftover. The store never removes it, and never reads a library through it.

with:

> It is neither a library file nor a leftover. The store never reads a library through it, and removes it only when it
> removes the library, last, and only while no one else holds the lease.

## "Local library": a new paragraph after "Inspecting"

> **Removing.** An app removes a library while it holds the library's lease exclusively, after closing its own
> connections and removing its own files. The store removes the database first, then its journal files and key check,
> then the leftovers, and last the lease's file; if the app asks, it then removes the folder, only if it is empty.
> A stop at any point leaves no library that opens; while any library file remains, creating is refused, and removing
> again finishes. Removing needs no key and never removes any other name.

## Row L35

Replace its result:

> Not a library file and not a leftover: inspecting doesn't report it, creating doesn't refuse it, and nothing in the
> store removes it

with:

> Not a library file and not a leftover: inspecting doesn't report it, creating doesn't refuse it, and only removing the
> library removes it (L39)

## New rows

| Id | What is wrong | Result |
| --- | --- | --- |
| L39 | Removing a library under its lease held exclusively, with its library files, leftovers, the lease's file, app files and look-alike names beside it | Every store name is gone, the lease's file last; every other name is left as it was |
| L40 | Removing where none of the library's files is there, with or without leftovers and the lease's file | Reported as no library; the leftovers and the lease's file are gone |
| L41 | Removing, stopped after any step | Nothing opens as the library; creating is refused while any library file remains; removing again leaves no store name |
| L42 | Removing with the lease held shared | Refused before anything changes |
| L43 | Removing while another process waits for the lease, or takes it at any step | Never two holders of the lease on the path; the other process ends busy, refused because the folder is gone, or holding the lease on the file at the path, with no library there |
| L44 | Removing with the folder to go, when anything but the store's names is in it | The folder and every other name stay; reported kept |
| L45 | Removing where a store name is a link, or a folder | A link is removed as a link, and nothing it points to changes; a folder stops the removal there, reported, with nothing after it touched |

## "L13 and L29 are the rows where files change"

Becomes:

> L13 and L29 are the rows where a library's files change: that is the repair. L39 to L41 remove them: that is the
> removal. Taking the lease may create the lease's file and nothing else.
