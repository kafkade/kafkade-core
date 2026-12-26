// swift-tools-version: 5.9
// Only for the security release rehearsal in specs/001-version-check. It is removed afterwards.
import PackageDescription

let package = Package(
    name: "KafkadeKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [
        .library(name: "KafkadeRehearsal", targets: ["KafkadeRehearsal"])
    ],
    targets: [
        .target(name: "KafkadeRehearsal", path: "swift/Sources/KafkadeRehearsal"),
        .testTarget(
            name: "KafkadeRehearsalTests",
            dependencies: ["KafkadeRehearsal"],
            path: "swift/Tests/KafkadeRehearsalTests"
        ),
    ]
)
