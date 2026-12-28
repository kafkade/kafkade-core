# Contract: KafkadeKeychain

Names may change in review; behaviour may not without a plan revision. All public types are `Sendable`.

```swift
public protocol KeychainStore: Sendable {
    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult
    func read(_ item: KeychainItem, prompt: String?) -> ReadResult
    func delete(_ item: KeychainItem) -> DeleteResult
}

public struct KeychainItem: Sendable, Hashable {
    public init(service: String, name: String, accessGroup: String,
                availability: Availability, faceID: FaceID)
    public static func databaseKey(library: LibraryID, service: String, accessGroup: String,
                                   availability: Availability, faceID: FaceID) -> KeychainItem
    public static func vaultKey(...) -> KeychainItem
    public static func headerSeen(...) -> KeychainItem
}

public struct LibraryID: Sendable, Hashable { public init?(bytes: Data) }   // exactly 16 bytes

public enum Availability: Sendable { case whileUnlocked, afterFirstUnlock }   // both "this device only"
public enum FaceID: Sendable { case none, userPresence, currentBiometry }

public enum ReadResult: Sendable {
    case found(Data), missing, notAvailableNow, cancelled, authenticationFailed, noLongerUsable
    case failed(OSStatus)
}
public enum SaveResult: Sendable { case saved, alreadyExists, passcodeNotSet, failed(OSStatus) }
public enum DeleteResult: Sendable { case deleted, failed(OSStatus) }   // deleting a missing item is `deleted`

public struct SystemKeychain: KeychainStore { public init() }
```

Rules (see [data-model.md](../data-model.md) and [research](../research.md)):

- Every query sets `kSecUseDataProtectionKeychain` and `kSecAttrSynchronizable: false`.
- `save(…, replacing: false)` on an existing item returns `alreadyExists` and changes nothing. `replacing: true`
  updates the bytes and keeps the item's protection as the new `KeychainItem` says.
- `prompt` is only the text the system shows with Face ID; it never decides anything.
- `ReadResult`, `SaveResult` and every type's `description` and `debugDescription` never include bytes. `found`'s
  description shows only the byte count.
- `bytes` must be 1 to 4,096 bytes; anything else is `failed(errSecParam)` without calling the Keychain.

## KafkadeTestSupport

```swift
public final class KeychainDouble: KeychainStore {   // Sendable; thread-safe
    public init(passcodeSet: Bool = true)   // without a passcode, Face ID items can't be saved
    public func failNextRead(with result: ReadResult)       // the next read returns `result`, once
    public func failNextSave(with result: SaveResult)       // the next save returns `result` and changes nothing
    public func failNextDelete(with result: DeleteResult)   // the next delete returns `result` and changes nothing
    public func simulateEnrolmentChange()   // every `currentBiometry` item becomes `noLongerUsable`
}
```

It keeps items in memory, keyed by service, access group and name, and follows every rule above. `KeychainConformance`
in the same module holds the shared behaviour checks, run against both `SystemKeychain` and `KeychainDouble`.
