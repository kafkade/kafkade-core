import Foundation

/// A library's 16-byte id, as the vault format makes it. Shown only as lowercase hexadecimal, in item names.
public struct LibraryID: Sendable, Hashable {
    let bytes: Data

    /// Exactly 16 bytes; anything else is `nil`.
    public init?(bytes: Data) {
        guard bytes.count == 16 else { return nil }
        self.bytes = Data(bytes)
    }

    var hex: String { bytes.map { String(format: "%02x", $0) }.joined() }
}

/// When an item can be read. Both are Apple's "this device only" classes: the item never syncs, and a backup restores
/// it only to the same device.
public enum Availability: Sendable, Hashable {
    /// Only while the device is unlocked.
    case whileUnlocked
    /// From the first unlock after the device starts.
    case afterFirstUnlock
}

/// Whether reading an item needs the person to authenticate. The system enforces it: it is set on the item itself.
/// Any value but `none` also needs a device passcode, and refuses to save without one.
public enum FaceID: Sendable, Hashable {
    case none
    /// Face ID, Touch ID or the passcode. Survives changes to enrolled faces or fingerprints.
    case userPresence
    /// Only the faces or fingerprints enrolled now. After they change, the item can't be used again.
    case currentBiometry
}

/// One Keychain item: where it lives and how it is protected. It holds no secret.
public struct KeychainItem: Sendable, Hashable {
    public let service: String
    public let name: String
    /// The app's Keychain access group. Required: without one, Apple writes to the app's default group but reads
    /// from every group the app can reach, so another group's item with the same name could be read or changed.
    public let accessGroup: String
    public let availability: Availability
    public let faceID: FaceID

    public init(service: String, name: String, accessGroup: String,
                availability: Availability, faceID: FaceID = .none) {
        self.service = service
        self.name = name
        self.accessGroup = accessGroup
        self.availability = availability
        self.faceID = faceID
    }

    /// A Standard library's database key: `database.<library_id>` (vault format, "Keys").
    public static func databaseKey(library: LibraryID, service: String, accessGroup: String,
                                   availability: Availability, faceID: FaceID = .none) -> KeychainItem {
        KeychainItem(service: service, name: "database.\(library.hex)", accessGroup: accessGroup,
                     availability: availability, faceID: faceID)
    }

    /// A Protected library's vault key: `vault.<library_id>`.
    public static func vaultKey(library: LibraryID, service: String, accessGroup: String,
                                availability: Availability, faceID: FaceID = .none) -> KeychainItem {
        KeychainItem(service: service, name: "vault.\(library.hex)", accessGroup: accessGroup,
                     availability: availability, faceID: faceID)
    }

    /// The key header revision and commit a Protected library's device remembers: `header-seen.<library_id>`.
    public static func headerSeen(library: LibraryID, service: String, accessGroup: String,
                                  availability: Availability) -> KeychainItem {
        KeychainItem(service: service, name: "header-seen.\(library.hex)", accessGroup: accessGroup,
                     availability: availability, faceID: .none)
    }

    /// Items hold 1 to 4,096 bytes.
    public static let maximumBytes = 4096

    var isValid: Bool { !service.isEmpty && !name.isEmpty && !accessGroup.isEmpty }
}
