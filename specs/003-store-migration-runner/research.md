# Research: A migration runner in kafkade-store

Checked on 2026-12-26. The SQLite test ran in a temporary project, since deleted. No app was changed.

## R1. Where the runner keeps its progress

- **Decision**: in the two numbers every SQLite database file already has in its header. `user_version` holds the last
  step reached, and `application_id` marks which migration set the file belongs to.
- **Evidence**: a test with `rusqlite` 0.44 showed that both numbers roll back with a cancelled step and become visible
  to other connections when it completes, and that a read-only connection can't change them.
- **Rationale**: it needs no extra table, as FR-003 requires. brega and rook already use `user_version` this way.
- **Alternatives**: a small table of applied steps, like `refinery`'s, which the design meant to avoid.

## R2. Naming a migration set inside a 32-bit number

- **Decision**: `application_id` holds a 32-bit fingerprint of the set's name, computed the same way on every device
  (P1).
- **Rationale**: it catches a set's migrations being run on another set's file. Two names sharing a fingerprint is very
  unlikely among a handful of sets, and the runner refuses duplicates within one app's sets in tests.
- **Special values**: 0 means "no set". A fingerprint that comes out as 0 is replaced by 1, so a marked file never
  looks unmarked.

## R3. Steps that can't run in one transaction

- **Finding**: fond's 13 and toku's 37 migration files contain no `VACUUM`, `ATTACH`, transaction statements or
  `PRAGMA` changes. All can run as all-or-nothing steps.
- **Decision**: every step runs in one transaction. A step that can't is refused in the app's tests, because SQLite
  reports an error when it runs.
- **Correction, from the build review on 2026-12-26**: SQLite doesn't always report an error. A `COMMIT` inside a step
  succeeds and makes the step's earlier statements permanent. So the runner reads each statement before running it and
  refuses transaction control, `ATTACH`, `DETACH`, `VACUUM` and `PRAGMA` (see the
  [runner contract](contracts/runner.md#rules)). `PRAGMA journal_mode = OFF` inside a step would let its changes
  survive a rollback.

## R4. Two openers at once

- **Decision**: each step takes the database's write lock first, then reads the progress again. A second opener waits
  for the lock, finds the step done, and moves on.
- **Waiting**: if the app hasn't set how long to wait for a lock, the runner waits up to 5 seconds per step, then gives
  the app back its own setting.

## R5. A database with tables but no marks

- **Finding**: a library made with `refinery` has tables, but both header numbers are still 0.
- **Decision**: the runner refuses such a file as "not empty and not marked". It never runs step 1 on it. The app first
  carries it over, as D3 decided, using the runner's function for that. The function only works on a file with no
  marks.

## R6. How an app lists its migrations

- **Decision**: an explicit list in the app's code, each entry a number, a name and the SQL text included from the app's
  existing files (P2).
- **Rationale**: no macros or build scripts, and the list is easy to review. fond's 13 and toku's 37 entries are short.
- **Alternatives**: a macro that reads a folder, which `refinery` uses. More machinery for little gain.

## R7. Catching an edited migration (D2)

- **Decision**: the runner provides a fingerprint of each step's SQL. Each app commits a list of fingerprints for its
  released steps, and a test fails if one changes (P3).
- **Fingerprint**: a simple, fixed 64-bit checksum written in the runner. It catches accidental edits; it isn't meant
  to resist a deliberate one, and it adds no dependency.

## R8. The SQLite library and its features

- **Decision**: `kafkade-store` depends on `rusqlite` 0.44 without choosing how SQLite is built. Each app keeps its own
  choice, and Cargo combines them.
- **Tests**: the runner's tests run on plain SQLite, and again on SQLCipher with an encrypted database, in CI (P4).

## R9. Release

- **Finding**: the release tool reads the version from the top-level `Cargo.toml`, runs formatting, tests and Clippy,
  and tags. The rehearsal used it twice.
- **Decision**: the workspace returns with `kafkade-store` as its only member, starting at 0.0.2, so that
  `release prepare minor` makes 0.1.0 (D1). The release adds `"fixes": []` to the list of affected versions.
- **Oldest Rust**: 1.91, the oldest an app supports (rook). CI checks it.
