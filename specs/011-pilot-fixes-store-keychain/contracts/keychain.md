# Contract: KafkadeKeychain's interface after this feature

Everything not listed here keeps its signature and behaviour from `v0.2.1`. Nothing here reads or returns an item's
bytes, and nothing decides what a result means for a library (FR-022): that stays in the app's Rust code.

## `KeychainStore`

```swift
public protocol KeychainStore: Sendable {
    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult   // unchanged
    func read(_ item: KeychainItem, prompt: String?) -> ReadResult                    // unchanged
    /// Unchanged in behaviour; now documented: finds the item by service, name and access group only. Availability
    /// and Face ID don't take part, so any `KeychainItem` with the listed name deletes it (spec D5, research R8).
    func delete(_ item: KeychainItem) -> DeleteResult

    /// New: whether `item` is there, by service, name and access group, without any prompt and without reading its
    /// bytes. An item that needs Face ID, or whose enrolment changed, exists.
    func exists(_ item: KeychainItem) -> ExistsResult

    /// New: the names of every item under `service` and `accessGroup`, sorted, without any prompt and without reading
    /// any bytes. Complete or a failure, never short. List while the device is unlocked (research R7).
    func list(service: String, accessGroup: String) -> ListResult
}
```

Both new calls are requirements with no default: an app's own `KeychainStore` conformers add them (research R9).

## Results

```swift
public enum ExistsResult: Sendable, Equatable {
    case exists
    case missing
    /// The device's state stops the question now, such as before the first unlock. Never "missing".
    case notAvailableNow
    case failed(OSStatus)
}

public enum ListResult: Sendable, Equatable {
    /// Every name, sorted; empty when there are none.
    case listed([String])
    case notAvailableNow
    case failed(OSStatus)
}
```

An empty `service` or `accessGroup`, or an invalid `item`, is `.failed(errSecParam)`, as the existing calls do.
`ListResult`'s description shows how many names it holds, not the names, as `ReadResult` hides bytes.

## `KafkadeTestSupport.KeychainDouble`

```swift
extension KeychainDouble {
    public func exists(_ item: KeychainItem) -> ExistsResult        // over its stored items
    public func list(service: String, accessGroup: String) -> ListResult
    public func failNextExists(with result: ExistsResult)
    public func failNextList(with result: ListResult)
}
```

An item made unusable by `simulateEnrolmentChange()` still exists and is still listed, as on a device.

## `KafkadeTestSupport.KeychainConformance`

`problems(in:accessGroup:otherAccessGroup:…)` gains checks, each a problem string when it fails:

- a saved item exists, and is missing after it is deleted;
- a saved item is listed under its service and access group, and not under `otherAccessGroup` when one is given;
- an unknown service lists as `.listed([])`.
