# Contract: what fond and toku change

Each app does this under its own short spec (D4), in its own repository, after the release exists. The order: toku
first, because it is furthest behind, then fond.

## 1. Licence

Move to AGPL-3.0 and the names policy, as kafkade-core has: the `LICENSE` file, `license` in `Cargo.toml`, the README's
licence section, and a `TRADEMARKS.md`. Any dependency the app's licence checks refuse under AGPL is resolved first.

## 2. Dependencies

- Add `kafkade-store` from the `v0.1.0` tag, as the [conventions](../../../docs/conventions.md#using-a-release-in-an-app)
  show, and allow only kafkade-core as a source from GitHub.
- Move `rusqlite` to 0.44, with the low-level SQLite library to match.
- Remove `refinery`.

## 3. Migration sets

| App | Set name | Steps | Today |
| --- | --- | --- | --- |
| fond | `fond-cli` | 10 | `crates/fond-store/migrations` |
| fond | `fond-vault` | 3 | `crates/fond-store/vault-migrations` |
| toku | `toku-library` | 27 | `crates/toku-db/migrations` |
| toku | `toku-sync-server` | 10 | `crates/toku-sync/migrations` |

The SQL files stay where they are and don't change. Each set lists them in order, keeping `refinery`'s step numbers.

## 4. Carrying over (D3)

When the app opens a library, before migrating:

1. If the runner says "unmarked, not empty" and `refinery`'s history table exists, read its highest step.
2. Call `adopt` with that step, and drop `refinery`'s table, in one transaction.
3. Then `migrate` as usual.

fond's vault calls its history table `vault_schema_history`; everything else uses `refinery_schema_history`. This code is
deleted once no test library from before the change can exist.

## 5. Other code that reads `refinery`

- toku's library check reads progress from the runner instead of `refinery`'s table.
- Tests that migrate to an older step use `migrate_to`.
- toku's `AGENTS.md` rule on migrations names the runner.

## 6. The fingerprint test (D2)

Each app commits the fingerprints of its released steps, and a test compares them with `fingerprints()`.

## Done when

The app's required checks pass, `refinery` is gone from `Cargo.lock`, and the version check reads the app on `v0.1.0`.
