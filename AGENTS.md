# Agent instructions

The only agent-instruction file. `CLAUDE.md` just imports it.

## Start here

Read [docs/design.md](docs/design.md), [docs/roadmap.md](docs/roadmap.md),
[docs/vault-format.md](docs/vault-format.md) and
[docs/conventions.md](docs/conventions.md). Only `kafkade-store`'s migration runner, released
in 0.1.0, and `kafkade-crypt`'s Phase 1 keys, not yet released, are built; everything else is
design, so never describe planned behaviour
as working. Don't turn a recommendation
into a decision; the maintainer decides.

## Boundaries

- **Share mechanisms and formats. Keep policy in the app.** No app names, schemas,
  merge rules or screens in shared code.
- **Code earns its place** when at least two apps need it and it protects data.
- **Rust decides, Swift carries.** Swift modules talk to Apple and move bytes. No
  Rust, UniFFI or C bindings in this repository's packages.
- `kafkade-crypt` has no file, network or platform access.
- Don't invent cryptography. Never fall back to plaintext, and never create, reset
  or replace a library because a key is missing or a check failed.
- No telemetry. No keys, codes, passphrases or content in logs or errors.
- **Any change to a saved or synced format needs a written specification and the
  maintainer's approval first**, with test vectors, including ones that must be
  refused.

## Public repository

- Never write about an unfixed weakness in an app here. Use that app's private
  vulnerability reporting.
- `.local/` holds private notes. Never publish, quote or un-ignore it.
- Test data is made up. Never use real libraries, keys or feeds.

## Spec-Driven Workflow

This repository uses [Spec Kit](https://github.com/github/spec-kit) v1.5.0 with the
kafkade preset (`presets/kafkade` in `kafkade/agentkit`).
`.specify/memory/constitution.md` points back to this file; this file stays
authoritative. The skills in `.claude/skills/` serve both Claude Code and Copilot CLI.

Choose the lightest layer that is safe:

1. **Roadmap:** phases and exit criteria in [docs/roadmap.md](docs/roadmap.md). Scope
   changes need the maintainer's approval.
2. **Issue:** the default for one small change that touches none of the below.
3. **Spec Kit feature** in `specs/NNN-short-name/`, created with `/speckit-specify`,
   `/speckit-plan`, `/speckit-tasks` and `/speckit-implement`. Required for formats,
   encryption, keys, storage, backup, recovery, deletion or sync; the interface apps
   use; the release and version check; work that spans several pull requests; or open
   decisions with real trade-offs.

**[docs/vault-format.md](docs/vault-format.md) is the format contract.** Specs link to it
and don't copy it. A change to a format goes there first, with the maintainer's
approval.

Run one Spec Kit command per maintainer request, then stop. The maintainer accepts the
spec before planning and the plan before tasks, and separately authorizes
implementation. Work only on tasks in the accepted list; if something else is needed,
stop and say so. Record an approval only when the maintainer states it.

Don't install Spec Kit's Git extension. Don't edit generated files under `.specify/` or
`.claude/skills/` by hand, except the constitution; change the preset in agentkit and
run `specify preset update`. If a command says PyYAML is required, set
`SPECKIT_PYTHON_EXECUTABLE` as the preset's README describes.

A spec is not a release. Specs add entries under `Unreleased` in `CHANGELOG.md` as they
merge. [Conventions](docs/conventions.md#releases) covers versions.

## Checks

`npm run lint:markdown` and `npm run check:affected`. For Rust: `cargo fmt --check`,
`cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` both
plain and with `--features sqlcipher-tests`, plus `cargo +1.91 check --locked`,
`scripts/check-crypt-deps.sh`, `cargo deny check`, and the web build in CI. The test vectors:
`vectors/crypt/make.py --check vectors/crypt/v0.json`, and regenerating must change nothing. Every
release needs an entry in `security/affected.json`. Add Swift checks with the first Swift
code, and include every required job in **CI Pass**. Never rename that job without a matching
change in `kafkade/github-infra`.

## Git

Agents never commit, push, tag, branch, use worktrees, or create pull requests or
releases. Use read-only Git commands. The maintainer reviews and submits everything.
