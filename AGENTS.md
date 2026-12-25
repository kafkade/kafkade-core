# Agent instructions

The only agent-instruction file. `CLAUDE.md` just imports it.

## Start here

Read [docs/design.md](docs/design.md), [docs/roadmap.md](docs/roadmap.md) and
[docs/conventions.md](docs/conventions.md). This is the design stage: there is no
code, so never describe planned behaviour as working. Don't turn a recommendation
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

## Checks

`npm run lint:markdown`. Add Rust and Swift checks together with the first code, and
include every required job in **CI Pass**. Never rename that job without a matching
change in `kafkade/github-infra`.

## Git

Agents never commit, push, tag, branch, use worktrees, or create pull requests or
releases. Use read-only Git commands. The maintainer reviews and submits everything.
