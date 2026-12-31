import Foundation

/// What reading an item found. Text forms never show the bytes, only how many there are.
public enum ReadResult: Sendable, Equatable {
    case found(Data)
    case missing
    /// The device is locked, or hasn't been unlocked since it started. Never the same as `missing`.
    case notAvailableNow
    case cancelled
    case authenticationFailed
    /// A `currentBiometry` item after the enrolled faces or fingerprints changed.
    case noLongerUsable
    /// Any other Keychain status, as its number only.
    case failed(OSStatus)
}

/// What saving an item did.
public enum SaveResult: Sendable, Equatable {
    case saved
    /// The item exists and replacing it wasn't allowed. Nothing changed.
    case alreadyExists
    /// Face ID was asked for on a device without a passcode. Nothing was saved.
    case passcodeNotSet
    case failed(OSStatus)
}

/// What deleting an item did. Deleting a missing item is `deleted`.
public enum DeleteResult: Sendable, Equatable {
    case deleted
    case failed(OSStatus)
}

/// Whether an item is there.
public enum ExistsResult: Sendable, Equatable {
    case exists
    case missing
    /// The device's state stops the question now, such as before the first unlock. Never the same as `missing`.
    case notAvailableNow
    case failed(OSStatus)
}

/// The names of an app's items under one service and access group. Text forms show how many, never the names, which
/// hold library ids.
public enum ListResult: Sendable, Equatable {
    /// Every name, sorted; empty when there are none.
    case listed([String])
    /// The device's state stops the question now. Never the same as an empty list.
    case notAvailableNow
    case failed(OSStatus)
}

extension ListResult: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    public var description: String {
        switch self {
        case .listed(let names): return "listed(\(names.count) names)"
        case .notAvailableNow: return "notAvailableNow"
        case .failed(let status): return "failed(\(status))"
        }
    }

    public var debugDescription: String { description }

    public var customMirror: Mirror { Mirror(self, children: [], displayStyle: .enum) }
}

extension ReadResult: CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    public var description: String {
        switch self {
        case .found(let bytes): return "found(\(bytes.count) bytes)"
        case .missing: return "missing"
        case .notAvailableNow: return "notAvailableNow"
        case .cancelled: return "cancelled"
        case .authenticationFailed: return "authenticationFailed"
        case .noLongerUsable: return "noLongerUsable"
        case .failed(let status): return "failed(\(status))"
        }
    }

    public var debugDescription: String { description }

    public var customMirror: Mirror { Mirror(self, children: [], displayStyle: .enum) }
}
