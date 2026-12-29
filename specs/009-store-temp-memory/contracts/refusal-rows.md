# Contract: additions to the vault format

Spec FR-008 adds two rows to [the vault format](../../../docs/vault-format.md#local-library-1)'s "Local library"
refusal rows. This is the exact wording proposed, for the maintainer to approve before it goes into the format as the
first task. Once there, the format is the contract and this file is only history.

## In "Records that must be refused", "Local library", after L18

| Id | What is wrong | Result |
| --- | --- | --- |
| L19 | Database code whose temporary storage is always a file, or that doesn't report that it can be memory | Unsafe database code, before any file is touched |
| L20 | A connection that doesn't report temporary storage in memory after it was asked for it | Unsafe database code. Opening changes nothing, and creating leaves nothing |

## In "Local library", after the key check table

> SQLCipher doesn't encrypt SQLite's temporary storage, so every connection to a library keeps it in memory.
