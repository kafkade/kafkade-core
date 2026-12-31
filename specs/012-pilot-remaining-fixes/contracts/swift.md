# Contract: the Swift interface after this feature

Everything not listed keeps its signature and behaviour from spec 011.

## `KafkadeKeychain` (O8)

```swift
public enum FaceID: Sendable, Hashable {
    /// No authentication is required to read the item. Renamed from `none` (D3).
    case notRequired
    case userPresence
    case currentBiometry
}
```

`KeychainItem`'s initializers and factories default to `.notRequired`.

## `KafkadeProtection` (M9, M10)

```swift
public enum Unreadable: Sendable, Equatable {
    case missing
    case notAFolder
    case failed(Int)
}

public enum FolderInspection: Sendable, Equatable {
    case inspected([URL: Inspection])
    case unreadable(Unreadable)
}

extension FileProtector {
    /// Changed: an unreadable folder is `.unreadable`, never an empty report (D5).
    public func inspect(_ folder: URL) -> FolderInspection
}

extension View {
    /// New: applied once to a scene's root view. On iOS, keeps one window above every sheet and alert in that scene,
    /// shown with `cover` while the scene isn't active (D4). On the Mac, the same as `coverWhenInactive`.
    public func coverScenesWhenInactive<Cover: View>(@ViewBuilder _ cover: @escaping () -> Cover) -> some View
}
```

Added during T019, so the hosted tests can drive it on iOS:

```swift
@MainActor
public final class CoverWindow {
    public let window: UIWindow
    public init<Cover: View>(scene: UIWindowScene, @ViewBuilder cover: () -> Cover)
    public func update(for phase: ScenePhase)
    public var isShowing: Bool { get }
}
```

`coverWhenInactive` and `shouldCover(_:)` are unchanged.
