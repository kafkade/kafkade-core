# Contract: kafkade-store's interface after this feature

Additions only. `create`, `open`, `Library::repair_key_check`, the migration runner and every existing result keep
their signatures and behaviour, except that the new refusal can now come first in the cases below.

## `UnsafeEngine`

```rust
#[non_exhaustive]
pub enum UnsafeEngine {
    NotSqlcipher,
    TooOld,
    WrongProvider,
    KeySupportNotBuilt,
    /// The database code could keep temporary storage, which SQLCipher doesn't encrypt, in files.
    TemporaryFiles,
}
```

`create` and `open` return `OpenError::UnsafeEngine(UnsafeEngine::TemporaryFiles)` for rows L19 and L20
([refusal rows](refusal-rows.md)). `Library::repair_key_check` can return it too, for L20 on its read-only check.

## The returned connection

Documented on `create`, `open`, `Library` and `Library::into_connection`, and in the crate documentation:

- Its temporary storage is in memory: `PRAGMA temp_store` is 2, and the database code's built-in setting lets that
  hold.
- The app must not change `temp_store`. Nothing stops it, and nothing catches it later.
- Any other connection the app opens to the library itself must set `temp_store = MEMORY` before it reads anything.
- The migration runner doesn't check it (spec D2).
