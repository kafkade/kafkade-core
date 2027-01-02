# Conventions

Layout, names and releases for the shared packages.

## One repository

All shared vault code, Rust and Swift, lives here. A security fix is then one change
and one release.

**What belongs here:** code that protects data, and that at least two apps need.
Other shared code, such as interface helpers or build scripts, would go in a
separate repository so that this one stays small enough to audit.

## Layout

Folders appear when their first real code does, not before. Today `Package.swift`, `Cargo.toml`,
`crates/kafkade-store/`, `crates/kafkade-crypt/`, `crates/kafkade-testkit/`, `swift/` and `vectors/`
exist; the rest of this tree is planned.

```text
kafkade-core/
├── Package.swift          one Swift package; must be at the top
├── Cargo.toml             one Rust workspace
├── crates/
│   ├── kafkade-crypt/
│   ├── kafkade-store/
│   ├── kafkade-backup/
│   ├── kafkade-sync/
│   └── kafkade-testkit/
├── swift/
│   ├── Sources/           one folder for each module
│   ├── Tests/
│   └── TestHost/          an XcodeGen app that hosts the tests needing the real Keychain
├── vectors/               test files that every implementation must agree on
└── docs/
```

Swift Package Manager downloads the whole repository, so keep large files out.

## Names

| Thing | Pattern | Example |
| --- | --- | --- |
| Repository | `kafkade-<area>` | `kafkade-core` |
| Rust crate | `kafkade-<job>` | `kafkade-crypt` |
| Rust import | `kafkade_<job>` | `kafkade_crypt` |
| Swift package | `KafkadeKit` | only one |
| Swift module | `Kafkade<Job>` | `KafkadeKeychain` |
| Release tag | `v<version>` | `v0.1.0` |
| Commit and label scope | the job alone | `feat(store): …`, `area:store` |

- **Use one plain word that says what it does.** Prefer `store` over `persistence`.
- **Never use an app's name.** Shared code doesn't know which app is using it.
- **No vague names** such as `common`, `utils` or `helpers`. `core` is only for this
  repository, never for a crate or module.
- **App bindings stay in the app**, under the app's own name, such as `kora-ffi`.
- **Saved formats have their own names and versions**, set in the format
  specification. Renaming a crate must never change a saved file.

## Releases

- **Everything shares one version**, Rust and Swift together.
- **Before 1.0**, a change that breaks apps raises the middle number, and anything
  else raises the last one.
- **A saved format has its own version.** Release notes say when it changes.
- **Tags never move.** A bad release is replaced by a new version. GitHub enforces
  this for every `v*` tag.
- **A release starts as a pull request** from a `release/vX.Y.Z` branch, as #39, #47 and
  #52 were. `release prepare <major|minor|patch>` raises every version and dates the
  `Unreleased` section of `CHANGELOG.md`, without committing. Then, by hand: a summary
  paragraph under the version's heading, the version's
  [`security/affected.json`](../security/affected.json) entry, the tag in
  [Using a release in an app](#using-a-release-in-an-app), and the status lines in
  `README.md`, `AGENTS.md` and [the roadmap](roadmap.md). After the tag, a second pull
  request records the release in each spec it carries, as #45, #49 and #53 did.
- The maintainer makes every release, with `release tag --push`. That also starts the
  private version check, and the tag publishes a GitHub release whose notes are that
  version's section of `CHANGELOG.md`. A tag without a section fails to publish.
  `gh release list` doesn't show draft releases, so check one with
  `gh release view vX.Y.Z` before saying it's missing.
- **Every release adds an entry to [`security/affected.json`](../security/affected.json)**,
  saying which security problems it fixes, which is often none. If a release tag has no
  entry, this repository's CI fails, and the version check reports every run as incomplete.

## Using a release in an app

Until the crates are on crates.io, apps use a release tag from GitHub.

**Rust**, in the app's workspace `Cargo.toml`:

```toml
[workspace.dependencies]
kafkade-crypt = { git = "https://github.com/kafkade/kafkade-core", tag = "v0.4.2", version = "0.4.2" }
```

`kafkade-testkit`, for the [shared checks](../crates/kafkade-testkit/README.md#shared-checks), is in releases
from `v0.2.1`. Take it from the same tag as the other crates, and add it to `[dev-dependencies]` only: it is for
tests, and never ships in an app.

**Swift**, in XcodeGen's `project.yml`:

```yaml
packages:
  KafkadeKit:
    url: https://github.com/kafkade/kafkade-core
    exactVersion: 0.4.2
```

`KafkadeKit` is in releases from `v0.2.1`; `v0.2.0` has no Swift package. Add each
product to the target that needs it: `KafkadeKeychain` and `KafkadeProtection` to the app, and
`KafkadeTestSupport` **only to test targets**. Its Keychain double forgets every key when the app
stops, so in a release build the app would find its key missing. Every Keychain item names the app's
access group, as its entitlements list it.

The app reads that group at launch from an Info.plist key it fills from the same build setting as
the entitlement, such as `$(AppIdentifierPrefix)com.example.app` under a key of its own, with
`Bundle.main.object(forInfoDictionaryKey:)`. If the key is missing, or still holds the unexpanded
`$(…)` text, the app refuses to start rather than use another group.

`KafkadeTestSupport` brings its own static copy of `KafkadeKeychain` into a test target hosted by the
app, so a hosted test has two copies of the module. Don't pass `KafkadeKeychain` values between the
app and the test bundle; build them in the test (spec 012, D7).

Keys cross from Swift to Rust as bytes. Rust wraps them in a zeroizing owner as soon as they arrive,
before it checks them. Swift can't wipe a `Data` reliably, since copies are shared, so it keeps a key's
`Data` only for the one call that hands it over.

From 0.4.0, an app asks whether a key is there with `exists`, never by reading it: `exists` shows no
prompt, and reports an item that needs Face ID as there. `list` returns the names of the app's items
under one service and access group; during a reset the person confirmed, while the device is unlocked,
the app lists them and deletes each name. A delete matches the service, name and access group only.
An app's own `KeychainStore` conformers, such as a test double, add `exists` and `list`
([spec 011](../specs/011-pilot-fixes-store-keychain/spec.md); a locked device is checked in #57).

An app that encrypts its library also turns on `kafkade-store`'s `sqlcipher` feature, next to its
own `rusqlite` SQLCipher build, and names the matching provider when it opens:

```toml
[dependencies]
kafkade-store = { workspace = true, features = ["sqlcipher"] }
rusqlite = { workspace = true, features = ["bundled-sqlcipher"] }
```

An Apple app ships CommonCrypto, but its Rust tests may run on Linux CI, where there is none. It
names the provider per target: `Provider::CommonCrypto` with `cfg(target_vendor = "apple")`, and
`Provider::OpenSsl` with vendored OpenSSL (`rusqlite`'s `bundled-sqlcipher-vendored-openssl`) under
`cfg(not(target_vendor = "apple"))`. In a workspace with several crates, Cargo unifies features, so
one crate's OpenSSL SQLCipher can reach the Apple build: keep the OpenSSL features under the
non-Apple `cfg`, and check the provider the Apple build opens with.

From 0.4.0, `kafkade-store` turns on none of `rusqlite`'s default features; an app that wants the
statement cache turns it on itself.

At launch, the app serializes its own start: nothing else touches the library while it decides. From 0.4.0 it does
that by holding the library's lease ([spec 011](../specs/011-pilot-fixes-store-keychain/spec.md)):
`Lease::exclusive` while it inspects, creates, repairs or removes the library, and `Lease::shared` while the library
is open. The lease needs no key, so a Protected app takes it before unlocking. It holds between processes on one
device, not across devices. Only `remove` removes the lease's file; nothing else may, nor the library's folder, while
another process of the app may hold the lease. On Windows, file locks are mandatory: while the lease is held exclusively, its empty file can't be
read, so a tool that reads every file in the folder runs without it held. An app whose library lives in an app group container releases a shared lease before it is
suspended, because iOS ends a suspended app that holds a file lock there (to be confirmed on a device, #57).

What the pilots learned about the lease (#25):

- **Always take it with a wait.** A process that starts another shares its open files with the new one until the new
  one runs its own program, so for that moment a lease the first process let go of can still look held. A take with no
  wait can then fail where a short wait succeeds.
- **There is no turning it from exclusive into shared**, or back: `flock` can't change a lock in place atomically
  ([spec 011, research R5](../specs/011-pilot-fixes-store-keychain/research.md#r5-the-leases-mechanism-spec-d4)). Let
  go of one and take the other, and write nothing to the library in between.
- **Two processes can't both launch into one library.** The second one's exclusive take waits for the first one's
  shared lease and then reports busy. A process that only reads an open library can take the lease shared, as long as
  it decides nothing.
- **One process holds a library once.** A second `Lease` on the same path in the same process waits like another
  process's would, so an app that takes the lease before each open can't open a library it already has open: that
  waits, then reports busy. Close the first, or go through the library already open.
- **Going back to a build on 0.3.x isn't supported.** That build sorts the lease's file as an unknown name and refuses
  the folder, changing nothing.
- **On Windows, taking the lease during a removal waits.** While another process removes the lease's file or its
  folder, taking the lease waits, then holds it, reports busy, or reports the folder gone (0.4.1).

From 0.4.1, to remove a library, such as on a reset the person confirmed, after a restore replaced it, or to discard an unfinished
first launch, the app takes `Lease::exclusive`, closes its own connections to the library, removes its own files beside
it by exact name, and then calls `kafkade_store::remove` with that lease
([spec 013](../specs/013-store-remove-library/spec.md)). It removes the library's files, the leftovers and, last, the
lease's file, and with `FolderChoice::RemoveIfEmpty` the folder if nothing else is in it. A stop part way leaves nothing
that opens, and removing again finishes. Forgetting the library's key stays the app's part.

An app that counts library folders, such as to find an interrupted first launch, tells them apart by what is in them: a
folder that `remove` kept because something else was in it holds none of the store's names, while an interrupted
creation leaves leftovers or library files. A test that checks a library after a rollback compares what it holds,
through SQLite (its header, schema and rows), never its bytes: SQLCipher writes the restored pages afresh.

`create` makes no folder. An app that names folders after the library, such as `stores/<library id>`,
makes the folder before it saves the new key, so a stop never leaves a key that no folder names.

It inspects the library's path, then creates or opens ([spec 010](../specs/010-store-inspect-create/spec.md)):

- **None of the library's files is there** (`present.any_library_file()` is `false`; leftovers don't count): create,
  with the app's migration set and `set.last_step()`. The library appears only once it is migrated. If the app saved
  a new key before an earlier attempt that stopped, it reuses that key exactly in this case.
- **The library reads, or needs a journal repaired**: open it, with repair allowed if the key check agrees, check
  `opened.header.standing(&SET)`, refusing a newer library or another app's, then migrate. From 0.4.0 that header is
  the one any rollback restored, and a refusal after a rollback leaves only the rollback (row L29).
- **Anything else** (not a file, not encrypted, doesn't open, or a library file without a database): refuse and tell
  the person. Never create over it.

Create at one path one at a time. A failed creation's `CreateError` says what that call left, but only a fresh
inspection says what is at the path.

From 0.4.2, an app whose library needs rows from the start, such as its device identity or vault
metadata, creates with `create_with` instead of `create`, and writes those rows in its step
([spec 014](../specs/014-store-create-first-rows/spec.md)). The store runs the step once, in one transaction, after
the migrations, and the library appears only once the rows are committed. So an app no longer needs a marker of its
own, such as a `.create.pending` file, for a library without its rows: one at the path always has them. In the step:

- Write rows only. Don't commit, roll back or change `user_version`, `application_id`, `temp_store` or the key: the
  store refuses it with `CreateError::FirstRowsRefused`, and nothing appears. A journal mode change is ignored.
- Return the app's own failure to stop; it comes back unchanged in `CreateWithError::FirstRows`, and nothing appears.
  Nothing of the step reaches the store's logs or errors.

```rust
let library = kafkade_store::create_with(path, &key, &app, provider, &SET, SET.last_step(), |tx| {
    tx.execute("INSERT INTO device (id, name) VALUES (?1, ?2)", (id, name))?;
    Ok::<(), rusqlite::Error>(())
})?;
```

A library's connection, from `create`, `create_with` or `open`, can't create files: the store opens it without
`SQLITE_OPEN_CREATE`, and a database attached to it opens the same way. So `ATTACH DATABASE` of a file that isn't there
yet, such as for an export under another key with `sqlcipher_export`, fails with `SQLITE_CANTOPEN`. Create the empty
file first with `File::create_new`, which also refuses a file already there; SQLite takes an empty file as a new
database. `temp_store` belongs to the connection, not to each database, so it stays in memory for an attached database
too; don't change it (#72).

Moving from 0.2.x, `create` takes the set and the step, and the app's separate `migrate` after it goes:

```rust
// 0.2.x
let mut library = kafkade_store::create(path, &key, &app, provider)?;
SET.migrate(&mut library)?;

// from 0.3.0
let library = kafkade_store::create(path, &key, &app, provider, &SET, SET.last_step())?;
```

Moving from 0.3.x to 0.4.0:

- Match `StoreError::Busy` where the runner's busy arrived as `StoreError::Database` or `StepFailed` with SQLite's
  busy code.
- Read `SqliteFailure::category()` instead of SQLite's codes; `StepFailed`'s step is in its `at` field.
- After a rollback, classify `opened.header` instead of inspecting again.
- Take the `Lease` instead of an app's own lock files; both may be held for one release while moving.
- Add `exists` and `list` to any `KeychainStore` conformer, and use `exists` and `list` instead of the app's own
  Keychain queries.
- Write `FaceID.notRequired` for `FaceID.none`.
- Handle `FileProtector.inspect`'s `FolderInspection`: `.inspected(report)`, or `.unreadable(reason)`, which was `[:]`.
- Turn on `rusqlite`'s `cache` feature yourself if you used prepared-statement caching through `kafkade-store`.
- Replace your own folder sorting with `kafkade_store::folder`, a Protected app's own name checks before unlock with
  `kafkade_store::present`, your own cover window with `coverScenesWhenInactive`, your own child-process test helpers
  with `kafkade_testkit::child`, and your own key-header `mac` check with `KeyHeader::verify`.

Rules:

- **Always use a release tag**, never a branch. Commit `Cargo.lock` and
  `Package.resolved`, which record the exact commit.
- **`Package.resolved` lives inside the generated Xcode project,** which the apps don't
  commit. Commit just that one file, and keep the rest ignored:
  `git add -f <App>.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved`.
  An app whose checks refuse files in the Xcode project needs an exception for this file.
- **Use the same version for Rust and Swift.**
- **Take every `kafkade-*` crate from the same place.** Cargo treats the GitHub and
  crates.io copies as different crates.
- **Local paths are for trying things out.** Don't merge them.

The app's `deny.toml` allows this one repository and nothing else:

```toml
[sources]
unknown-git = "deny"
required-git-spec = "tag"
allow-git = ["https://github.com/kafkade/kafkade-core"]
```

### Security checks can't see GitHub installs

`cargo deny` matches advisories only for crates from crates.io. In a test on
2026-12-25, a crate with a known vulnerability failed the check when it came from
crates.io, and **passed silently** when it came from a GitHub tag.

So until the crates are on crates.io, the [version check](../specs/001-version-check/spec.md)
is the only warning an app gets. It runs privately, in `kafkade/github-infra`, every 3 hours
and after every release, so that nothing public names an app on an affected version. Moving
to crates.io fixes this for Rust, and only changes the dependency line. Swift always
needs the version check.
