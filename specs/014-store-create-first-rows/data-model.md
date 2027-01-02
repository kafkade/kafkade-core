# Data model: Let an app write its first rows before a new library appears

Nothing here is saved by the store; these are the values the new call takes and returns. The interface is in
[contracts/store.md](contracts/store.md).

## First-rows step (new)

| Field | Meaning | Rule |
| --- | --- | --- |
| step | The app's code, run once on the new library's transaction | Gets only the transaction; returns success or the app's own failure `E` (research R2) |

## CreateWithError (new)

What the new call returns when it doesn't return a library. Generic over the app's failure `E`.

| Variant | When | What is left |
| --- | --- | --- |
| Store(CreateError) | Anything creating itself refuses or fails, as today, plus `FirstRowsRefused` | As `CreateError` says |
| FirstRows(E) | The app's step returned its failure | None of the library's files; the temporary database removed |

## CreateError (changed)

Gains one variant; it is already `#[non_exhaustive]`, so no app breaks.

| Variant | When | What is left |
| --- | --- | --- |
| FirstRowsRefused(FirstRowsChange) | The step changed something the store protects (research R3) | None of the library's files; the temporary database removed |

## FirstRowsChange (new)

What the step changed. `#[non_exhaustive]`.

| Value | Meaning |
| --- | --- |
| Transaction | The step ended the store's transaction itself |
| Marks | The library's `application_id` or `user_version` |
| TemporaryStorage | Its temporary storage, no longer in memory |
| Key | The library no longer opens with the key, or reads another header, after the step |

## Creating with first rows: states after a stop

| Stopped after | At the path |
| --- | --- |
| Making, migrating, or writing the first rows (not committed) | Only leftovers |
| Committing the first rows, before the link | Only leftovers |
| The link, before the key check | The library, with every first row; opening says the key check needs repair (L24) |
| The key check | The library, with every first row |
