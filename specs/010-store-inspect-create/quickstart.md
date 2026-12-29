# Quickstart: validating inspecting and creating

Run from the repository root. Every library in these tests is made up, in a temporary folder.

## The SQLite behaviours the design relies on

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --test readonly_probe
```

Expected: passes on macOS, Linux and Windows (the **Store on Windows** job), including the new tests pinning
[research R1 and R2](research.md): the `nolock` probe changes nothing and tells the journal formats apart, and plain
read-only creates side files for a WAL-format library with a stray journal.

## Inspecting changes nothing (L21, L22)

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --test inspect
```

Expected: one test per state in row L21 and L22, each comparing the folder's names, sizes and SHA-256 before and after,
and the exact report ([data model](data-model.md#inspection)).

## Creating appears only when migrated (L23 to L26)

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --lib create
cargo test --locked -p kafkade-store --features sqlcipher-tests --test create
```

Expected: the interruption test kills creation at every point, including before and after each migration step's
commit, and finds no library file or a library at the creation step (L23, L24); the simulated failure at each stage
returns the stage in [research R6](research.md#r6-when-the-library-counts-as-published-and-what-a-failure-says); a
failing step is reported with nothing published (L25); bad sets and steps are refused with no file touched (L26).

## Opening's stray-journal case (L27)

```sh
cargo test --locked -p kafkade-store --features sqlcipher-tests --lib open
cargo test --locked -p kafkade-store --features sqlcipher-tests --test refusals
```

Expected: opening a write-ahead-log library with a stray journal, stopped at its existing point "before the writable
open", finds every file as it was, and the same library with a wrong key is refused with every file as it was (L27);
rows L1 to L20 pass unchanged.

## Both builds and the shared checks

```sh
cargo test --locked
cargo test --locked -p kafkade-store --features sqlcipher-tests
```

Expected: both pass. The plain build still refuses creating and inspecting as unsafe database code (L1). The shared
checks C1 to C4 in `tests/shared_checks.rs` and `kafkade-testkit`'s example app pass on the new `create`.

## The rest of the checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo +1.91 check --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked -p kafkade-store --no-deps
npm run lint:markdown
```

Expected: all pass.
