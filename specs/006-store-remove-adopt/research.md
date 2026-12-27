# Research: Remove `adopt` from kafkade-store's migration runner

Checked on 2026-12-27 against this repository's `main` (`f057545`), toku's `main` (`eddce71`) and fond's `main`
(`d88d448`).

## R1: What the removal touches

- **Decision**: Remove `MigrationSet::adopt`, its private helper `mark_adopted`, `StoreError::NotAdoptable` and its
  message, and the header's `has_tables` field with the query column that fills it. Reword `UnmarkedNotEmpty`'s
  description so it no longer suggests `adopt`.
- **Rationale**: In `crates/kafkade-store/src/runner.rs`, `has_tables` is read only by `mark_adopted`, and the savepoint
  path exists only in `adopt`; `migrate`, `migrate_to` and `progress` use `has_objects` and their own transactions. So
  nothing they do changes (FR-004). Leaving `has_tables` would be an unused field that Clippy flags.
- **Alternatives considered**: keeping `has_tables` for a later use (none is planned; it can come back with one).

## R2: The tests

- **Decision**: In `crates/kafkade-store/tests/runner.rs`, remove the three tests that exist for `adopt`
  (`adopt_carries_over_a_database_made_another_way`, `adopt_joins_the_apps_transaction`,
  `adopt_refuses_what_it_cant_carry_over`) and the `AdoptCase` type. In three other tests
  (`a_connection_without_a_journal_is_refused`, `progress_works_on_a_read_only_connection_and_migrating_is_refused`,
  `check_refuses_badly_numbered_sets_before_anything_runs`), remove only the `adopt` assertion and any line that
  existed only to set it up.
- **Rationale**: FR-005. Each of those three tests checks `migrate` or `migrate_to` against the same refusal before the
  `adopt` line, so their coverage of the runner stays. `UnmarkedNotEmpty` keeps its own tests, which don't use `adopt`.
- **Alternatives considered**: none; any other change to the tests is out of scope.

## R3: Proving toku and fond still build (SC-004)

- **Decision**: Clone each app's `main` into a temporary folder with `git clone --local`, then run
  `cargo check` there (without `--locked`), with `--config` patching the kafkade-core git source to this
  checkout's `crates/kafkade-store`. Nothing in the apps' own checkouts changes.
- **Rationale**: Both apps take `kafkade-store` from the `v0.1.0` tag. A patch points them at the changed crate without
  editing their files; the clone keeps their `Cargo.lock` and `target` untouched. `--locked` can't be used, because the
  patch changes the lock file inside the clone, which is then deleted.
- **Alternatives considered**: editing the apps' `Cargo.toml` (changes their checkouts); waiting for the release (finds
  a break only after tagging).
