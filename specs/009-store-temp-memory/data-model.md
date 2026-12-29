# Data model: keeping SQLite's temporary storage in memory

Nothing is saved, and no file format changes. What changes is what `kafkade-store` decides about a connection.

## The new unsafe-database-code kind

`UnsafeEngine::TemporaryFiles`: the database code could keep temporary storage in unencrypted files. One kind for both
new rows, because an app's answer is the same either way: fix its build.

| Case | Row | When | Files |
| --- | --- | --- | --- |
| Built-in setting 0, missing, repeated or unknown | L19 | `engine::check`, before any file | Untouched |
| Setting memory didn't hold on the in-memory connection | L20 | `engine::check`, before any file | Untouched |
| Setting memory didn't hold on a library connection | L20 | `prove` or `create::make`, before the key | `open`: unchanged. `create`: its temporary database removed, nothing at the path |

Its message: "the database code could keep temporary storage in unencrypted files". No path, key or content.

## What decides

Two pure functions in `engine.rs`, each tested with every value [research](research.md) names:

- **Built-in setting allows memory**: given the list of compile options, yes only when exactly one is `TEMP_STORE=1`,
  `TEMP_STORE=2` or `TEMP_STORE=3`
  ([R3](research.md#r3-reading-the-built-in-setting)).
- **Setting held**: given what `PRAGMA temp_store` returned after it was set, yes only for a row with 2
  ([R2](research.md#r2-what-a-connection-reports), [R4](research.md#r4-an-unknown-pragma)).

## Order of checks

1. `engine::check` on an in-memory connection: SQLCipher (L1), its version (L2), the key and provider (L1, L3), then
   the built-in setting (L19) and setting memory there (L20). The existing rows keep their results.
2. Every library connection: set memory and read it back (L20), then the key, the provider and page 1, as spec 005.

## What the app gets

A `Library` whose connection reports `temp_store` 2 on code whose built-in setting is 1, 2 or 3, so all its
temporary storage is in memory ([R1](research.md#r1-where-sqlite-decides-between-memory-and-a-file)). The app must not
set it back; a connection the app opens itself must set it (D2 leaves the runner unchanged).
