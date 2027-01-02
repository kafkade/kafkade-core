# Agent instructions

The only agent-instruction file. `CLAUDE.md` just imports it.

## Start here

Read [docs/design.md](docs/design.md), [docs/roadmap.md](docs/roadmap.md),
[docs/vault-format.md](docs/vault-format.md) and
[docs/conventions.md](docs/conventions.md). Only `kafkade-store`'s migration runner, released
in 0.1.0, and `kafkade-crypt`'s Phase 1 keys and `kafkade-store`'s safe opening, released in 0.2.0,
and the `KafkadeKeychain` and `KafkadeProtection` Swift modules and `kafkade-testkit`, released in 0.2.1, and
`kafkade-store` keeping SQLite's temporary storage in memory, released in 0.2.2, and `kafkade-store`'s inspecting
and its creating of a library that appears only once migrated, released in 0.3.0, and the pilots' fixes
(specs 011 and 012: the lease, busy and error categories, Keychain `exists` and `list`, and `KeyHeader::verify`),
released in 0.4.0, and `kafkade-store`'s removing of a library under its lease, released in 0.4.1, and its creating
of a library with an app's first rows (`create_with`), released in 0.4.2, are built;
everything else is design, so never describe planned behaviour as working. Don't turn a recommendation
into a decision; the maintainer decides.

Work left by the previous session is the open `Session handoff:` issue, first in the
roadmap issue. If `.local/HANDOFF.md` exists, read it too: it holds the handoff's private
details.

Put the answer itself, such as a command or a value, in your final message, and never
point back to earlier output. When a command is documented, give that one first.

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

Each Spec Kit feature lives on its own branch. `/speckit-specify` creates
it through Spec Kit's Git extension, from the default branch, with the same
`NNN-short-name` as its spec directory. Use `/speckit-kafkade-switch` to move
between features: it stashes unfinished work under the branch's name,
switches, fast-forwards, restores that branch's stash, and points
`.specify/feature.json`, which Git ignores, at the branch's spec. The preset
replaces the extension's auto-commit with `/speckit-git-commit`, which stages
the work and proposes a commit without making it. Do not edit
generated files under `.specify/` or `.claude/skills/` by hand, except the constitution; change the
preset in agentkit and update it with `specify preset update`. Spec Kit's
scripts need a Python with PyYAML: if a command reports that PyYAML is
required, set `SPECKIT_PYTHON_EXECUTABLE` as the preset README describes
rather than installing packages into the system Python.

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
change in `kafkade/github-infra`. On a pull request, CI runs only the jobs `scripts/ci-plan.sh` picks from the
changed files; a path it doesn't know runs everything. A new job or folder gets its line there and a case in
`scripts/ci-plan.test.sh`, and a new job its entry in **CI Pass**'s list.

## Git Policy

**Agents never create a commit; the maintainer makes every one.** Within
that rule, agents may:

- read Git state, and `git fetch`;
- stage with `git add`;
- create and switch branches with `git switch`, `/speckit-specify`, and
  `/speckit-kafkade-switch`;
- `git stash push` with a message, and `git stash pop` or `git stash apply`;
- update with `git pull --ff-only`;
- push a feature branch the maintainer has committed to, with
  `git push -u origin <branch>` the first time.

Agents never commit or amend, merge, rebase, cherry-pick, revert, reset,
restore or check out files over changes, clean, tag, drop or clear stashes,
delete branches, force-push, or push the default branch. They don't create or
change pull requests, issues, or milestones unless the maintainer asks.

After each change, stage it and propose a commit as `/speckit-git-commit`
describes: show the staged files and a ready `git commit -m '…'` command with
a message in this repository's commit style, then stop. The maintainer
reviews, edits, and runs it.
