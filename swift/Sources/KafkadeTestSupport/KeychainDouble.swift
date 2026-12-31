import Foundation
import KafkadeKeychain
import Security

/// A Keychain for apps' tests. It keeps items in memory and follows every rule `SystemKeychain` does, and a test can
/// make it return each failure the real one can (spec 007, FR-011). Never link it into a release build: it forgets
/// every key when the app stops, so the app would find its key "missing" at the next launch.
public final class KeychainDouble: KeychainStore, @unchecked Sendable {
    private struct Key: Hashable {
        let service: String
        let accessGroup: String
        let name: String
    }

    private struct Stored {
        var bytes: Data
        var faceID: FaceID
        var usable: Bool
    }

    private let lock = NSLock()
    private var items: [Key: Stored] = [:]
    private var nextRead: ReadResult?
    private var nextSave: SaveResult?
    private var nextDelete: DeleteResult?
    private var nextExists: ExistsResult?
    private var nextList: ListResult?
    private var passcodeSet: Bool

    /// - Parameter passcodeSet: whether the pretend device has a passcode; without one, Face ID items can't be saved.
    public init(passcodeSet: Bool = true) {
        self.passcodeSet = passcodeSet
    }

    public func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult {
        lock.withLock {
            if let result = nextSave { nextSave = nil; return result }
            guard Self.isValid(item), (1...KeychainItem.maximumBytes).contains(bytes.count) else {
                return .failed(errSecParam)
            }
            if item.faceID != .notRequired, !passcodeSet { return .passcodeNotSet }
            let key = Self.key(item)
            if items[key] != nil, !replacing { return .alreadyExists }
            items[key] = Stored(bytes: Data(bytes), faceID: item.faceID, usable: true)
            return .saved
        }
    }

    public func read(_ item: KeychainItem, prompt: String?) -> ReadResult {
        lock.withLock {
            if let result = nextRead { nextRead = nil; return result }
            guard Self.isValid(item) else { return .failed(errSecParam) }
            guard let stored = items[Self.key(item)] else { return .missing }
            return stored.usable ? .found(stored.bytes) : .noLongerUsable
        }
    }

    public func delete(_ item: KeychainItem) -> DeleteResult {
        lock.withLock {
            if let result = nextDelete { nextDelete = nil; return result }
            guard Self.isValid(item) else { return .failed(errSecParam) }
            items[Self.key(item)] = nil
            return .deleted
        }
    }

    public func exists(_ item: KeychainItem) -> ExistsResult {
        lock.withLock {
            if let result = nextExists { nextExists = nil; return result }
            guard Self.isValid(item) else { return .failed(errSecParam) }
            return items[Self.key(item)] == nil ? .missing : .exists
        }
    }

    public func list(service: String, accessGroup: String) -> ListResult {
        lock.withLock {
            if let result = nextList { nextList = nil; return result }
            guard !service.isEmpty, !accessGroup.isEmpty else { return .failed(errSecParam) }
            let names = items.keys.filter { $0.service == service && $0.accessGroup == accessGroup }.map(\.name)
            return .listed(names.sorted())
        }
    }

    /// The next read returns `result`, whatever is stored. Only that one read.
    public func failNextRead(with result: ReadResult) { lock.withLock { nextRead = result } }

    /// The next save returns `result` and changes nothing. Only that one save.
    public func failNextSave(with result: SaveResult) { lock.withLock { nextSave = result } }

    /// The next delete returns `result` and changes nothing. Only that one delete.
    public func failNextDelete(with result: DeleteResult) { lock.withLock { nextDelete = result } }

    /// The next `exists` returns `result`, whatever is stored. Only that one.
    public func failNextExists(with result: ExistsResult) { lock.withLock { nextExists = result } }

    /// The next `list` returns `result`, whatever is stored. Only that one.
    public func failNextList(with result: ListResult) { lock.withLock { nextList = result } }

    /// As if the person changed their enrolled faces or fingerprints: every `currentBiometry` item becomes
    /// `noLongerUsable`; other items are unchanged.
    public func simulateEnrolmentChange() {
        lock.withLock {
            for (key, stored) in items where stored.faceID == .currentBiometry { items[key]?.usable = false }
        }
    }

    private static func key(_ item: KeychainItem) -> Key {
        Key(service: item.service, accessGroup: item.accessGroup, name: item.name)
    }

    private static func isValid(_ item: KeychainItem) -> Bool {
        !item.service.isEmpty && !item.name.isEmpty && !item.accessGroup.isEmpty
    }
}

extension KeychainDouble: CustomReflectable, CustomStringConvertible {
    /// Shows nothing it holds, so a dump in a test log can't show a key.
    public var customMirror: Mirror { Mirror(self, children: []) }
    public var description: String { "KeychainDouble" }
}
