import Foundation

/// The file protection classes an app may choose. There is no "none": the module can't be asked to remove protection.
/// Which class suits a library is the app's choice: under `.complete`, files can't be opened while the phone is locked.
public enum FileProtection: Sendable, Hashable, CaseIterable {
    case complete
    case completeUnlessOpen
    case completeUntilFirstUserAuthentication
}

/// What a protection request did.
public enum ProtectionResult: Sendable, Equatable {
    case applied
    /// The platform has no file protection classes, such as macOS. Nothing changed.
    case notSupported
    /// A file operation failed, as its error code only, never a path. Running the request again applies the rest.
    case failed(Int)
}

/// One item's protection, as read back.
public struct Inspection: Sendable, Equatable {
    /// The class the system reports, or `nil` where it reports none.
    public let protection: FileProtection?
    /// Whether the item, or a folder it is in, up to the folder inspected, is excluded from device backups.
    public let excludedFromBackup: Bool

    public init(protection: FileProtection?, excludedFromBackup: Bool) {
        self.protection = protection
        self.excludedFromBackup = excludedFromBackup
    }
}
