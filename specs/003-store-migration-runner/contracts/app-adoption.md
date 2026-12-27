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

> D3 was reversed, and `adopt` was removed before `v0.2.0` by [spec 006](../../006-store-remove-adopt/spec.md). This section is kept as the record.

When the app opens a library, before migrating:

1. If the runner says "unmarked, not empty" and `refinery`'s history table exists, read its highest step.
2. Call `adopt` with that step, and drop `refinery`'s table, in one transaction: begin it with `BEGIN IMMEDIATE`, ask
   the runner again (another opener may have carried it over first), call `adopt`, drop the table, and commit. `adopt`
   works inside the caller's transaction ([runner contract](runner.md#rules)).
3. Then `migrate` as usual.

fond's vault calls its history table `vault_schema_history`; everything else uses `refinery_schema_history`. This code is
deleted once no test library from before the change can exist.

**fond's own mark.** fond already writes its own `application_id` ("fond" for a vault, "fcli" for a command-line home),
so the runner would see such a file as another set's and refuse to adopt it. fond's spec decides this (its D5): before
step 1, fond clears its own mark, so `adopt` sees an unmarked file. The runner's set mark then replaces fond's, and
`fond-vault` and `fond-cli` become how fond tells the two kinds of file apart. If fond stops between clearing and
adopting, the file is unmarked with its old history table still there, and the next open carries it over again. The
runner and its interface don't change.

## 5. Other code that reads `refinery`

- toku's library check reads progress from the runner instead of `refinery`'s table.
- Tests that migrate to an older step use `migrate_to`.
- toku's `AGENTS.md` rule on migrations names the runner.

## 6. The fingerprint test (D2)

Each app commits the fingerprints of its released steps, and a test compares them with `fingerprints()`.

## Done when

The app's required checks pass, `refinery` is gone from `Cargo.lock`, and the version check reads the app on `v0.1.0`.
