#!/usr/bin/env bash
# Fails if kafkade-store turns on any of rusqlite's default features for an app that turns them off (spec 012, M8).
# Builds a small app crate in a temporary folder that depends on kafkade-store by path, with rusqlite's defaults off,
# and checks the features Cargo resolves for rusqlite.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
app=$(mktemp -d)
trap 'rm -rf "$app"' EXIT
mkdir "$app/src"
echo 'fn main() {}' > "$app/src/main.rs"
cat > "$app/Cargo.toml" <<TOML
[package]
name = "store-features-check"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
kafkade-store = { path = "$root/crates/kafkade-store" }
rusqlite = { version = "0.44", default-features = false }

[workspace]
TOML

tree=$(cd "$app" && cargo tree --quiet -e features -i rusqlite)
if grep -q 'rusqlite feature "default"\|rusqlite feature "cache"' <<<"$tree"; then
  echo "kafkade-store turns on rusqlite's default features:" >&2
  echo "$tree" >&2
  exit 1
fi
echo "kafkade-store turns on none of rusqlite's default features."
