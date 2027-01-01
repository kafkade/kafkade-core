#!/usr/bin/env bash
# Tests scripts/ci-plan.sh: which jobs run for a set of changed files. Run: bash scripts/ci-plan.test.sh
set -euo pipefail

plan="$(dirname "$0")/ci-plan.sh"
failures=0

# expect <event> <jobs that run, space-separated, or "none"> <changed files...>
expect() {
  local event=$1 want=$2
  shift 2
  local got
  got=$(printf '%s\n' "$@" | EVENT=$event bash "$plan" | sed -n 's/=true$//p' | tr '\n' ' ' | sed 's/ $//')
  [ -n "$got" ] || got=none
  if [ "$got" != "$want" ]; then
    echo "FAIL: $event [$*]: expected '$want', got '$got'"
    failures=$((failures + 1))
  fi
}

all="markdown rust vectors dependencies swift"

expect pull_request "markdown" "specs/011-pilot-fixes-store-keychain/plan.md"
expect pull_request "markdown" "README.md" "docs/roadmap.md"
expect pull_request "none" "specs/011-pilot-fixes-store-keychain/contracts/example.json" "LICENSE"
expect pull_request "none" "security/affected.json"
expect pull_request "rust" "crates/kafkade-store/src/lease.rs"
expect pull_request "rust" "crates/kafkade-store/README.md"
expect pull_request "rust dependencies" "crates/kafkade-crypt/Cargo.toml"
expect pull_request "markdown rust dependencies" "Cargo.toml" "Cargo.lock" "CHANGELOG.md"
expect pull_request "dependencies" "deny.toml"
expect pull_request "rust vectors" "vectors/crypt/v0.json"
expect pull_request "swift" "swift/Sources/KafkadeKeychain/KeychainStore.swift"
expect pull_request "swift" "Package.swift"
expect pull_request "markdown" "package-lock.json"
expect pull_request "$all" ".github/workflows/ci.yml"
expect pull_request "$all" "scripts/ci-plan.sh"
expect pull_request "$all" ".github/workflows/release.yml"
expect pull_request "$all" "a-new-folder/file.txt"
expect pull_request "$all" "Makefile"
expect pull_request "$all" ""
expect push "$all" ""
expect schedule "$all" ""
expect workflow_dispatch "$all" ""

if [ "$failures" -gt 0 ]; then
  echo "$failures failed"
  exit 1
fi
echo "ci-plan: all cases pass"
