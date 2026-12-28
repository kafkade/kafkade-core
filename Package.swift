// swift-tools-version: 6.0
// KafkadeKit: the kafkade apps' shared Swift code. Plain Swift: no Rust, generated bindings or C inside.
// Swift only moves bytes and talks to Apple; every decision stays in each app's Rust code (docs/design.md).

import PackageDescription

let package = Package(
    name: "KafkadeKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "KafkadeKeychain", targets: ["KafkadeKeychain"]),
        .library(name: "KafkadeProtection", targets: ["KafkadeProtection"]),
        // For apps' test targets only: a Keychain that forgets everything at every launch.
        .library(name: "KafkadeTestSupport", targets: ["KafkadeTestSupport"]),
    ],
    targets: [
        .target(name: "KafkadeKeychain", path: "swift/Sources/KafkadeKeychain"),
        .target(name: "KafkadeProtection", path: "swift/Sources/KafkadeProtection"),
        .target(
            name: "KafkadeTestSupport",
            dependencies: ["KafkadeKeychain"],
            path: "swift/Sources/KafkadeTestSupport"
        ),
        .testTarget(
            name: "KafkadeKeychainTests",
            dependencies: ["KafkadeKeychain", "KafkadeTestSupport"],
            path: "swift/Tests/KafkadeKeychainTests"
        ),
        .testTarget(
            name: "KafkadeProtectionTests",
            dependencies: ["KafkadeProtection", "KafkadeKeychain"],
            path: "swift/Tests/KafkadeProtectionTests"
        ),
        .testTarget(name: "VerifyFirst", path: "swift/Tests/VerifyFirst"),
    ],
    swiftLanguageModes: [.v6]
)
