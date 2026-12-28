# Quickstart: validating the Swift modules

Run from the repository root on a Mac with Xcode. CI does the same on `macos-26` with Xcode 26.6 (the **Swift** job).

## On macOS and in the Simulator

```sh
swift build
swift test                       # the test double, protection logic with a fake, the cover, secrecy
xcodebuild test -scheme KafkadeKit-Package \
  -destination 'platform=iOS Simulator,name=<an iOS 17 or later simulator>'   # unhosted: the Keychain refuses
xcodegen generate --spec swift/TestHost/project.yml
xcodebuild test -project swift/TestHost/KafkadeTestHost.xcodeproj -scheme KafkadeTestHost \
  -destination 'platform=iOS Simulator,name=<an iOS 17 or later simulator>'   # hosted: the real Keychain
```

Expected:

- `KeychainConformance` finds no problem in `KeychainDouble` or `SystemKeychain` (SC-002).
- Saved device-only items read back in a "this device only" class, not synchronizable (SC-003).
- The secrecy test finds no key byte in any result's text (SC-005).
- The sample keeps a database key and protects a library folder with the modules alone (SC-007).
- Two hosted tests are skipped in the Simulator: the protection read-back and the Face ID prompt.

## Once on an iPhone, when the maintainer has a signing team (plan Revision 3, amended)

The Simulator reports no file protection class and doesn't enforce Face ID. The maintainer runs the hosted tests once
on a physical iPhone, signed with their own team, and authenticates when the Face ID test asks:

```sh
xcodegen generate --spec swift/TestHost/project.yml
xcodebuild test -project swift/TestHost/KafkadeTestHost.xcodeproj -scheme KafkadeTestHost \
  -destination 'platform=iOS,name=<the iPhone>' -allowProvisioningUpdates \
  DEVELOPMENT_TEAM=<team id> CODE_SIGN_IDENTITY="Apple Development" CODE_SIGNING_REQUIRED=YES
```

Expected: every test passes; only the two Simulator-only checks in `VerifyFirstHosted.swift` are skipped. `protectionReadsBackOnADevice` proves SC-004, and
`readingAFaceIDItemAsksThePersonOnADevice` shows the system asks before handing over a Face ID item. Record the result
in the plan's Verification table.

The repository's other checks stay as they are: `cargo test --locked`, `npm run lint:markdown`, and the rest.
