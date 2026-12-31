import Foundation
import LocalAuthentication
import Security

/// The device's Keychain. Every item is a generic password in the data protection Keychain, never synchronizable,
/// in one of Apple's "this device only" classes (spec 007, research R1).
public struct SystemKeychain: KeychainStore {
    public init() {}

    public func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult {
        guard item.isValid, (1...KeychainItem.maximumBytes).contains(bytes.count) else { return .failed(errSecParam) }
        if item.faceID != .notRequired, !Self.passcodeIsSet() { return .passcodeNotSet }
        guard let protection = Self.protection(for: item) else { return .failed(errSecParam) }

        var add = Self.query(for: item)
        add[kSecValueData as String] = bytes
        for (key, value) in protection { add[key] = value }
        let status = SecItemAdd(add as CFDictionary, nil)
        switch status {
        case errSecSuccess:
            return .saved
        case errSecDuplicateItem where !replacing:
            return .alreadyExists
        case errSecDuplicateItem:
            // One step: the Keychain updates the bytes and the protection together, or leaves the item as it was.
            var changes: [String: Any] = [kSecValueData as String: bytes]
            for (key, value) in protection { changes[key] = value }
            let updated = SecItemUpdate(Self.query(for: item) as CFDictionary, changes as CFDictionary)
            return updated == errSecSuccess ? .saved : .failed(updated)
        default:
            return .failed(status)
        }
    }

    public func read(_ item: KeychainItem, prompt: String?) -> ReadResult {
        guard item.isValid else { return .failed(errSecParam) }
        var query = Self.query(for: item)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        if let prompt {
            let context = LAContext()
            context.localizedReason = prompt
            query[kSecUseAuthenticationContext as String] = context
        }
        func copy() -> (OSStatus, Data?) {
            var out: CFTypeRef?
            let status = SecItemCopyMatching(query as CFDictionary, &out)
            return (status, out as? Data)
        }
        var (status, bytes) = copy()
        var probe: OSStatus?
        if status == errSecItemNotFound {
            probe = Self.probe(item)
            // The item may have been added between the two queries: read it again before calling it unusable.
            if probe == errSecSuccess { (status, bytes) = copy() }
        }
        if status == errSecSuccess {
            guard let bytes else { return .failed(errSecDecode) }
            return .found(bytes)
        }
        return Self.readResult(status: status, probe: status == errSecItemNotFound ? probe : nil)
    }

    /// What a failed read means. `probe` is the status of asking, without any prompt, whether the item is there at
    /// all; it is asked only when the read found nothing (research R4).
    static func readResult(status: OSStatus, probe: OSStatus?) -> ReadResult {
        switch status {
        case errSecItemNotFound:
            switch probe {
            case errSecItemNotFound: return .missing
            // The item is there but its bytes can't be had: its Face ID enrolment changed.
            case errSecSuccess: return .noLongerUsable
            case errSecInteractionNotAllowed: return .notAvailableNow
            case let other?: return .failed(other)
            case nil: return .failed(status)
            }
        case errSecInteractionNotAllowed: return .notAvailableNow
        case errSecUserCanceled: return .cancelled
        case errSecAuthFailed: return .authenticationFailed
        default: return .failed(status)
        }
    }

    public func delete(_ item: KeychainItem) -> DeleteResult {
        guard item.isValid else { return .failed(errSecParam) }
        let status = SecItemDelete(Self.query(for: item) as CFDictionary)
        return status == errSecSuccess || status == errSecItemNotFound ? .deleted : .failed(status)
    }

    public func exists(_ item: KeychainItem) -> ExistsResult {
        guard item.isValid else { return .failed(errSecParam) }
        return Self.existsResult(status: Self.probe(item))
    }

    /// What asking whether an item is there, without any prompt, means.
    static func existsResult(status: OSStatus) -> ExistsResult {
        switch status {
        case errSecSuccess: return .exists
        case errSecItemNotFound: return .missing
        case errSecInteractionNotAllowed: return .notAvailableNow
        default: return .failed(status)
        }
    }

    public func list(service: String, accessGroup: String) -> ListResult {
        guard !service.isEmpty, !accessGroup.isEmpty else { return .failed(errSecParam) }
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecUseDataProtectionKeychain as String: true,
            kSecAttrSynchronizable as String: false,
            kSecAttrAccessGroup as String: accessGroup,
            kSecMatchLimit as String: kSecMatchLimitAll,
            kSecReturnAttributes as String: true,
        ]
        let context = LAContext()
        context.interactionNotAllowed = true
        query[kSecUseAuthenticationContext as String] = context
        var out: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &out)
        return Self.listResult(status: status, found: out)
    }

    /// What a list query's status and attributes mean. A name that isn't text fails the whole list, so a list is never
    /// silently short (research R7).
    static func listResult(status: OSStatus, found: CFTypeRef?) -> ListResult {
        switch status {
        case errSecSuccess:
            guard let items = found as? [[String: Any]] else { return .failed(errSecDecode) }
            var names: [String] = []
            for attributes in items {
                guard let name = attributes[kSecAttrAccount as String] as? String else { return .failed(errSecDecode) }
                names.append(name)
            }
            return .listed(names.sorted())
        case errSecItemNotFound: return .listed([])
        case errSecInteractionNotAllowed: return .notAvailableNow
        default: return .failed(status)
        }
    }

    /// The attributes that find `item`, and nothing else: the data protection Keychain, the item's access group,
    /// never synchronizable.
    static func query(for item: KeychainItem) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: item.service,
            kSecAttrAccount as String: item.name,
            kSecUseDataProtectionKeychain as String: true,
            kSecAttrSynchronizable as String: false,
            kSecAttrAccessGroup as String: item.accessGroup,
        ]
    }

    /// The item's class, or its access control when it needs Face ID (research R3). `nil` if Apple refuses it.
    static func protection(for item: KeychainItem) -> [String: Any]? {
        let flags: SecAccessControlCreateFlags
        switch item.faceID {
        case .notRequired:
            let accessible = item.availability == .whileUnlocked
                ? kSecAttrAccessibleWhenUnlockedThisDeviceOnly : kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            return [kSecAttrAccessible as String: accessible]
        case .userPresence: flags = .userPresence
        case .currentBiometry: flags = .biometryCurrentSet
        }
        guard let access = SecAccessControlCreateWithFlags(
            nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, flags, nil) else { return nil }
        return [kSecAttrAccessControl as String: access]
    }

    /// Whether the device has a passcode, asked without any prompt.
    static func passcodeIsSet() -> Bool {
        var error: NSError?
        let can = LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: &error)
        return can || error?.code != LAError.passcodeNotSet.rawValue
    }

    /// The status of asking for the item's attributes only, never prompting: `errSecSuccess` if it is there.
    static func probe(_ item: KeychainItem) -> OSStatus {
        var query = query(for: item)
        query[kSecReturnAttributes as String] = true
        let context = LAContext()
        context.interactionNotAllowed = true
        query[kSecUseAuthenticationContext as String] = context
        var out: CFTypeRef?
        return SecItemCopyMatching(query as CFDictionary, &out)
    }
}
