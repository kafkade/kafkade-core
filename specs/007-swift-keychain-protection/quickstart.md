# Quickstart: validating the Swift modules

Run from the repository root on a Mac with the Xcode the plan records.

```sh
swift build                                   # macOS, both modules and KafkadeTestSupport
swift test                                    # behaviour tests against the test double; protection on macOS
xcodebuild test -scheme KafkadeKit-Package \
  -destination 'platform=iOS Simulator,name=<an iOS 17 or later simulator>'   # the same tests against the real Keychain
```

Expected:

- Every behaviour test passes against both `KeychainDouble` and `SystemKeychain` (SC-002).
- Each read result in [data-model.md](data-model.md#read-results) is produced at least once, by the real Keychain or,
  where the Simulator can't cause it, by the test double, with the reason in the plan (SC-001).
- Saved device-only items read back with a "this device only" class and not synchronizable (SC-003).
- Every file in a protected folder, including new ones, reads back with the class and backup exclusion (SC-004).
- The secrecy test finds no key byte in any result's text (SC-005).
- The sample keeps a database key and protects a library folder using only the modules (SC-007).

The repository's other checks stay as they are: `cargo test --locked`, `npm run lint:markdown`, and the rest.
