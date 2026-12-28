# Contract: KafkadeProtection

```swift
public enum FileProtection: Sendable { case complete, completeUnlessOpen, completeUntilFirstUserAuthentication }

public enum ProtectionResult: Sendable, Equatable { case applied, notSupported, failed(Int) }

public struct FileProtector: Sendable {
    public init()
    /// Applies `protection` to `folder` and every file in it; new files in it take the folder's class.
    public func protect(_ folder: URL, with protection: FileProtection) -> ProtectionResult
    /// Excludes `folder` and its contents from device backups.
    public func excludeFromBackup(_ folder: URL) -> ProtectionResult
    /// Reads back each item's class (nil where the platform has none) and backup exclusion.
    public func inspect(_ folder: URL) -> [URL: (protection: FileProtection?, excludedFromBackup: Bool)]
}

extension View {
    /// Shows `cover` over the content whenever the scene isn't active.
    public func coverWhenInactive<Cover: View>(@ViewBuilder _ cover: () -> Cover) -> some View
}
public func shouldCover(_ phase: ScenePhase) -> Bool   // the one decision, tested directly
```

Rules:

- There is no way to ask for "no protection".
- On a platform without file protection classes (macOS), `protect` returns `notSupported` and changes nothing.
- Errors carry a number only, never a path.
