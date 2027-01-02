# Contract: `kafkade-store`'s creating with first rows

The public interface this feature adds, for the plan's review. Names may change in implementation; behaviour may not.
Types are in [data-model.md](../data-model.md); why each works as it does is in [research.md](../research.md).

## `kafkade_store::create_with`

```rust
pub fn create_with<E>(
    path: &Path,
    key: &DatabaseKey,
    app: &AppId,
    provider: Provider,
    set: &MigrationSet,
    step: u32,
    first_rows: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), E>,
) -> Result<Library, CreateWithError<E>>;
```

- Refuses and checks exactly as `create` does, before touching any file, and returns those as
  `CreateWithError::Store`.
- Makes and migrates the library under a temporary name to `step`, then opens one `IMMEDIATE` transaction on it and
  runs `first_rows` once with it (research R1).
- If `first_rows` returns `Err(e)`: rolls back, removes the temporary database, and returns
  `CreateWithError::FirstRows(e)`, untouched. Nothing is at the path.
- If it returns `Ok`: refuses with `CreateError::FirstRowsRefused` if the transaction ended, or if the library's marks or
  temporary storage changed; otherwise commits, closes, reopens the temporary database with `key` to
  check it still opens with the same header, and refuses if not (research R3). On a refusal nothing is at the path.
- Then publishes as `create` does: the library appears at `path` in one step, with every first row, followed by its
  key check.
- Passes `first_rows` nothing but the transaction; logs nothing; formats nothing of `E`.

### Calling it

```rust
let library = kafkade_store::create_with(path, &key, &app, provider, &SET, SET.last_step(), |tx| {
    tx.execute("INSERT INTO device (id, name) VALUES (?1, ?2)", (id, name))?;
    Ok::<(), rusqlite::Error>(())
})?;
```

## `CreateWithError<E>`, `FirstRowsChange`, `CreateError::FirstRowsRefused`

As [data-model.md](../data-model.md) lists them. `CreateWithError<E>` implements `Debug` and `Display` when `E` does,
and `std::error::Error` when `E: std::error::Error`; the store's part holds no path, key or SQL.

## Unchanged

`create` behaves exactly as before, runs no new stop point, and rows L16 and L21 to L28 keep their results (FR-007).
