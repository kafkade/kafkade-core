# Contract: changes to the runner's interface

Everything in [spec 003's runner contract](../../003-store-migration-runner/contracts/runner.md) stays, except:

| Item | Change |
| --- | --- |
| `MigrationSet::adopt(&self, conn, step) -> Result<Progress, StoreError>` | Removed |
| `StoreError::NotAdoptable { reason }` | Removed |
| `StoreError::UnmarkedNotEmpty` | Kept. Description: "The database has schema objects but no set's mark." No mention of `adopt` |

`StoreError` stays `#[non_exhaustive]`. Code that names a removed item fails to compile; no app does (spec, "Current
behavior and evidence").
