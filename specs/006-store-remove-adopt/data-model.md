# Data model: Remove `adopt` from kafkade-store's migration runner

No saved data changes. The runner keeps its progress in the database header exactly as in 0.1.0
([spec 003](../003-store-migration-runner/data-model.md)): `application_id` holds the set's mark and `user_version`
the last step applied. Only migrating writes them now; `adopt` was the one other writer.

| Database state | 0.1.0 | After this change |
| --- | --- | --- |
| Empty, unmarked | Migrated from step 1 | The same |
| Marked for this set | Migrated from its step | The same |
| Unmarked, with schema objects | `UnmarkedNotEmpty`; `adopt` could mark it | `UnmarkedNotEmpty`, nothing changed; no way to mark it |
| Unmarked, numbered | `UnmarkedNumbered` | The same |
| Another set's mark | `AnotherSet` | The same |
