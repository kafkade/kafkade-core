# Contract: additions to the vault format

Spec FR-006 says which names beside a library are the store's (D2), and FR-005 and FR-007 add two rows. This is the
exact wording proposed, for the maintainer to approve before it goes into the format as the first task. No byte of any
saved format changes.

## In "Local library", after the paragraph on the lease's file

> **Names beside a library.** The store's names are exactly these: the five library files, the two kinds of leftover,
> and the lease's file. Every other name in a library's folder is the app's, so an app keeps its own files there, such
> as `library.db.khdr`. A new store name is a change to this format, which checks it against the names apps use.

## In the "Local library" refusal rows, after L36

| Id | What is wrong | Result |
| --- | --- | --- |
| L37 | Sorting a library's folder that holds library files, leftovers, the lease's file, app files and look-alike names | Each name in exactly one group; only exact store names are the store's |
| L38 | Asking which library files are there without the key | The same answer inspecting gives; no file opened or changed |
