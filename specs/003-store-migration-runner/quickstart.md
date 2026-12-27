# Quickstart: proving it works

Nothing here works yet. The interface is in [contracts/runner.md](contracts/runner.md), and what the apps change is in
[contracts/app-adoption.md](contracts/app-adoption.md).

## 1. kafkade-store

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo test --locked                         # plain SQLite
cargo test --locked --features sqlcipher-tests   # the same tests, encrypted
cargo +1.91 check --locked                  # the oldest Rust an app supports
npm run check:affected && npm run lint:markdown
```

Expect every test in the runner contract to pass in both runs. **CI Pass** must require the Rust job.

## 2. Release

On `main`, after merging: `release prepare minor` makes 0.1.0, then `release tag --push` releases it. The list of
affected versions says it fixes nothing. The version check starts by itself.

## 3. toku, then fond

In each app, under its own spec: the licence, then the dependencies, then the migration sets, carrying over, and the
fingerprint test. The app's required checks must pass on its pull request.

Then:

- `version-check run` shows the app on `v0.1.0`, with nothing unknown.
- `refinery` no longer appears in the app's `Cargo.lock`.
- A test library made by the previous build opens, and its tables are unchanged.

## 4. All apps on one SQLite library

Every active app's `Cargo.lock` shows `rusqlite` 0.44. brega, which never used `refinery`, moves in its own small change,
as the maintainer decided on 2026-12-26 (spec 002 only proved it on a branch).
