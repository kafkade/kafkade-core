#!/usr/bin/env bash
# Fails if kafkade-crypt's normal dependencies, on every target, differ from crates/kafkade-crypt/allowed-dependencies.txt.
# Each one on the list was checked for file, network and platform access; only getrandom has any, as the system's
# random source (spec 004, plan P2). A new dependency needs a deliberate change to the list.
set -euo pipefail
cd "$(dirname "$0")/.."
allowed=crates/kafkade-crypt/allowed-dependencies.txt
actual=$(cargo tree --locked -p kafkade-crypt -e normal --target all --prefix none \
  | awk '{print $1}' | grep -vx 'kafkade-crypt' | sort -u)
expected=$(grep -v '^#' "$allowed" | sed '/^$/d' | sort -u)
if [[ "$actual" != "$expected" ]]; then
  echo "kafkade-crypt's dependencies differ from $allowed:" >&2
  diff <(echo "$expected") <(echo "$actual") >&2 || true
  exit 1
fi
echo "kafkade-crypt's dependencies match $allowed."
