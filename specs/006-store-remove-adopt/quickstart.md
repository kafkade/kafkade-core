# Quickstart: validating the removal of `adopt`

Run from the repository root.

```sh
grep -rn "adopt\|NotAdoptable" crates/kafkade-store/src   # expected: nothing (SC-001)
cargo test --locked -p kafkade-store                      # plain SQLite (SC-002)
cargo test --locked -p kafkade-store --features sqlcipher-tests
cargo test --locked -p kafkade-store --test runner unmarked   # the unmarked-with-tables refusal (SC-003)
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features sqlcipher-tests -- -D warnings
cargo +1.91 check --locked
npm run lint:markdown
```

toku and fond still build (SC-004), each in a throwaway clone so their checkouts don't change:

```sh
core="$PWD"
for app in toku fond; do
  tmp=$(mktemp -d) && git clone -q --local --branch main ~/dev/kafkade/$app "$tmp/$app"
  (cd "$tmp/$app" && cargo check --workspace \
    --config "patch.'https://github.com/kafkade/kafkade-core'.kafkade-store.path='$core/crates/kafkade-store'")
  rm -rf "$tmp"
done
```

Expected: every command passes, and both apps compile.
