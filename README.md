# kafkade-core

Shared privacy and vault code for the kafkade apps, in Rust and Swift.

**Status: early.** The first shared code is `kafkade-store`'s migration runner, released
in 0.1.0 and used by toku and fond. `kafkade-crypt`'s keys and `kafkade-store`'s safe opening
followed in 0.2.0, for the pilot apps to adopt. The first Swift modules, `KafkadeKeychain` and
`KafkadeProtection`, and `kafkade-testkit`, with the shared checks, followed in 0.2.1, and 0.2.2 keeps
SQLite's temporary storage in memory. 0.3.0 adds inspecting a library, and creates one that appears only once it is
migrated. 0.4.0 carries the fixes the three pilot apps needed: a lease on a library's path, busy and error categories,
and Keychain checks without a prompt. 0.4.1 removes a library under its lease, its lease's
file last, and 0.4.2 creates a library with an app's first rows.
Everything else is design. 0.0.1 and 0.0.2 were
a rehearsal of a security release. The runner was reviewed by two AI models; nothing here
has had an outside expert's review.

- [`kafkade-store`](crates/kafkade-store): opens an encrypted library safely, refusing unsafe
  database code and never creating or replacing a library because a check failed; and
  applies an app's database migrations, each step all or nothing, with progress kept in the
  database itself.
- [`kafkade-crypt`](crates/kafkade-crypt): keys from the vault format: key derivation, the
  Protected key header, the recovery code and the key check.
- [`kafkade-testkit`](crates/kafkade-testkit): for apps' tests only: a scanner for plaintext and keys
  left in a library's files, interruption checks that stop an operation in a child process, and the
  four shared checks every app passes.
- [`KafkadeKit`](swift/Sources): Swift modules that keep keys in device-only Keychain items, with
  Face ID set on the item itself, and protect a library's files.
- [Test vectors](vectors/crypt): cases every implementation of those keys must agree on, made by
  a second, independent program.
- [Design](docs/design.md): the shared packages and the common vault format.
- [Vault format](docs/vault-format.md): the approved specification, at version 0 until it is final.
- [Roadmap](docs/roadmap.md): the order of work.
- [Conventions](docs/conventions.md): layout, names, releases, and how an app uses
  a release.
- [Licensing](docs/licensing.md): one licence for every kafkade app.
- [Affected versions](security/affected.json): every release, and the security problems
  it fixes.

## The promise it serves

1. Your data is never mined or sold, and never given to anyone for tracking or
   advertising.
2. When an app sends your library through a cloud service, the content is
   encrypted first, with keys only you hold.
3. Nothing is shared with other people unless you choose to share it.
4. You can take your data out, and you can delete it.

This is the goal, not a description of every app today. Two limits always apply:

- A cloud service still sees that you used it, when, and roughly how much.
- Features that fetch something, such as book covers or podcast feeds, tell that
  service what was fetched. Apps must say so, including when it happens
  automatically.

## Licence

[AGPL-3.0](LICENSE). Anyone who distributes a changed version must offer its source.
The names and logos aren't part of the licence; see [TRADEMARKS.md](TRADEMARKS.md).
