# kafkade-core Constitution

This constitution adopts the repository's agent instructions instead of
restating them, so the project has one source of principles. Agents load
`AGENTS.md` in every session; Spec Kit phases read this file and follow it
there.

## Core Principles

### I. AGENTS.md governs

`AGENTS.md` is authoritative. The sections listed under "Principle sections"
below are this project's non-negotiable principles. Read `AGENTS.md` in full
before any Spec Kit phase. Where a Spec Kit template or command conflicts with
it, `AGENTS.md` wins; note the conflict in the artifact.

### II. Product truth and scope

`docs/design.md` describes what is being built and why. `docs/roadmap.md` is the scope
source of truth: its phases, exit criteria and settled decisions. There are no
requirement IDs yet, so every spec cites the phase and exit criterion it serves.
`docs/vault-format.md` is the contract for every saved and synced format. Specs link to
it and never restate or override it. `docs/conventions.md` covers names, layout and
releases.

### III. Maintainer approval gates

Each phase (specify, plan, tasks, implement) needs the maintainer's explicit
approval before the next begins. Agents never record an approval the
maintainer didn't give, and a recommendation is not a decision. Accepting a
plan doesn't authorize implementation unless the maintainer says so.

### IV. Evidence over claims

A requirement is met only when a named check demonstrates it. Record the
exact command or procedure and its result; mark anything that needs hardware,
credentials, or maintainer access as blocked rather than passed.

### V. Git and tracker boundaries

Follow the Git Policy in `AGENTS.md`. Unless it says otherwise, agents leave
every change uncommitted for maintainer review and don't create or change
branches, commits, pull requests, issues, or milestones without explicit
authorization.

### VI. Specs are not releases

Implementing a spec adds `Unreleased` changelog entries; it doesn't bump a
version, tag, or publish. The maintainer cuts releases, following the release
policy in `AGENTS.md`.

## Principle sections

- Boundaries
- Public repository
- Checks
- Git Policy

## Governance

Amend principles in `AGENTS.md` through the normal review process, not here.
Change this file only when the list of principle sections or the product
truth documents change, and bump its version: MINOR when a section is added
or removed, PATCH for wording.

**Version**: 1.0.1 | **Ratified**: 2026-12-25 | **Last Amended**: 2026-12-27
