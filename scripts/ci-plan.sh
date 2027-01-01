#!/usr/bin/env bash
# Decides which jobs of .github/workflows/ci.yml run.
#
# Input: a pull request's changed files, one per line, on standard input, and
#   EVENT  the workflow's event: pull_request, push, schedule or workflow_dispatch
#
# Output, each `true` or `false`, in the form GitHub's step outputs take:
#   markdown      Markdown
#   rust          Rust, and Store on Windows
#   vectors       Vectors
#   dependencies  Dependencies
#   swift         Swift
# Affected versions isn't here: it checks every release tag, so it always runs.
#
# Only a pull request runs less than everything. A path this script doesn't know runs everything, so a new
# folder is tested until someone says here what reads it.
set -euo pipefail

markdown=false rust=false vectors=false dependencies=false swift=false

everything() {
  markdown=true rust=true vectors=true dependencies=true swift=true
}

if [ "${EVENT:-}" != pull_request ]; then
  everything
else
  changed=0
  while IFS= read -r file || [ -n "$file" ]; do
    [ -n "$file" ] || continue
    changed=$((changed + 1))
    case "$file" in
      # What decides the plan: a change to it is tested by everything.
      .github/workflows/ci.yml | scripts/ci-plan.sh | scripts/ci-plan.test.sh)
        everything ;;
      crates/*/Cargo.toml)
        rust=true dependencies=true ;;
      # Crate READMEs included: a crate may build its documentation from them.
      crates/*)
        rust=true ;;
      Cargo.toml | Cargo.lock | rust-toolchain.toml)
        rust=true dependencies=true ;;
      deny.toml)
        dependencies=true ;;
      # The Rust tests read the vectors too.
      vectors/*)
        rust=true vectors=true ;;
      scripts/check-crypt-deps.sh | scripts/check-store-features.sh)
        rust=true ;;
      Package.swift | Package.resolved | swift/*)
        swift=true ;;
      .markdownlint-cli2.jsonc | package.json | package-lock.json | .node-version)
        markdown=true ;;
      # Checked only by Affected versions, which always runs.
      security/* | scripts/check-affected.mjs) ;;
      # Read by no build or test; their Markdown is linted.
      *.md)
        markdown=true ;;
      specs/* | .specify/* | .claude/* | docs/* | .github/ISSUE_TEMPLATE/* | LICENSE | .gitignore) ;;
      *)
        everything ;;
    esac
  done
  # No changed files is a mistake somewhere, not a reason to test nothing.
  if [ "$changed" -eq 0 ]; then everything; fi
fi

echo "markdown=$markdown"
echo "rust=$rust"
echo "vectors=$vectors"
echo "dependencies=$dependencies"
echo "swift=$swift"
