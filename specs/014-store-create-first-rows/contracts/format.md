# Contract: the vault format's creating text and rows, as proposed

The change FR-010 asks for, worded for [docs/vault-format.md](../../../docs/vault-format.md#local-library). It goes
there first, once the maintainer approves this wording, and before any code. No saved byte changes; the format's
version doesn't change.

## "Local library": "Creating"

After:

> A library at the path has always reached that step.

add:

> An app may give its first rows to creating: rows it needs before it can use the library, such as the device's
> identity. Creating writes them in their own transaction after the migrations and before the library appears, so a
> library at the path has them too. If writing them fails, or changes the library's marks, temporary storage or key,
> nothing appears. Writing them can't change the journal format: SQLite keeps it inside the transaction.

## New rows

| Id | What is wrong | Result |
| --- | --- | --- |
| L46 | Creating with first rows, stopped at any step, including while they are written | None of the library's files at the path and only leftovers; or the library with every first row |
| L47 | Creating with first rows whose writing fails | The app's failure, unchanged; nothing appears at the path |
| L48 | Creating with first rows whose writing ends the transaction, or changes the library's marks or temporary storage | Refused with what changed; nothing appears at the path |
| L49 | Creating with first rows whose writing changes the library's key | Refused; nothing appears at the path |
| L50 | Creating with first rows whose writing tries to change the journal format | The journal format stays as it was; the library appears with the rows |
