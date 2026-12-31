import Foundation

/// Applies file protection and backup exclusion to a library's folder, and reads both back (spec 007, User Story 3).
/// Errors carry a number only, never a path.
public struct FileProtector: Sendable {
    let fileSystem: any ProtectionFileSystem

    public init() {
        fileSystem = AppleFileSystem()
    }

    init(fileSystem: any ProtectionFileSystem) {
        self.fileSystem = fileSystem
    }

    /// Applies `protection` to `folder` and every file and folder in it. On iOS, files made in it later take the
    /// folder's class. On a platform without protection classes, returns `notSupported` and changes nothing.
    public func protect(_ folder: URL, with protection: FileProtection) -> ProtectionResult {
        let root = folder.path
        guard fileSystem.isFolder(root) else { return .failed(NSFileNoSuchFileError) }
        guard fileSystem.supportsProtection else { return .notSupported }
        do {
            try fileSystem.setProtection(protection, at: root)
            for path in try fileSystem.contents(of: root) {
                try fileSystem.setProtection(protection, at: path)
            }
            return .applied
        } catch {
            return .failed((error as NSError).code)
        }
    }

    /// Excludes `folder`, and so everything in it, from device backups.
    public func excludeFromBackup(_ folder: URL) -> ProtectionResult {
        let root = folder.path
        guard fileSystem.isFolder(root) else { return .failed(NSFileNoSuchFileError) }
        do {
            try fileSystem.setExcludedFromBackup(at: root)
            return .applied
        } catch {
            return .failed((error as NSError).code)
        }
    }

    /// Reads back `folder`'s and each item's class and backup exclusion. An item counts as excluded when it, or a
    /// folder it is in up to `folder`, is: Apple marks only the folder (research R5). A folder that can't be read is
    /// `.unreadable`, with the reason, never an empty report (spec 012, M10).
    ///
    /// The iOS Simulator applies classes but reads every one back as `nil`; check classes on a device. The Mac has no
    /// protection classes: `protect` returns `notSupported`, every class reads back `nil`, and only backup exclusion
    /// is reported.
    public func inspect(_ folder: URL) -> FolderInspection {
        let root = folder.path
        guard fileSystem.exists(root) else { return .unreadable(.missing) }
        guard fileSystem.isFolder(root) else { return .unreadable(.notAFolder) }
        let contents: [String]
        do {
            contents = try fileSystem.contents(of: root)
        } catch {
            return .unreadable(.failed((error as NSError).code))
        }
        var report: [URL: Inspection] = [:]
        for path in [root] + contents {
            var excluded = false
            var current = path
            while true {
                if fileSystem.isExcludedFromBackup(at: current) { excluded = true; break }
                let parent = (current as NSString).deletingLastPathComponent
                // Stop at the folder inspected, and never climb above it, including at "/".
                guard current != root, parent != current, parent.count >= root.count else { break }
                current = parent
            }
            report[URL(fileURLWithPath: path)] = Inspection(protection: fileSystem.protection(at: path),
                                                            excludedFromBackup: excluded)
        }
        return .inspected(report)
    }
}

/// Why a folder couldn't be inspected.
public enum Unreadable: Sendable, Equatable {
    /// Nothing is at that path.
    case missing
    /// Something is there, but not a folder.
    case notAFolder
    /// The folder couldn't be listed, as the system's error number. Never a path.
    case failed(Int)
}

/// What inspecting a folder found.
public enum FolderInspection: Sendable, Equatable {
    /// The folder and everything in it, at any depth.
    case inspected([URL: Inspection])
    /// The folder couldn't be read.
    case unreadable(Unreadable)
}

/// The file operations `FileProtector` needs, so tests can check its logic where the system can't report a class
/// back, such as the iOS Simulator (plan Revision 3).
protocol ProtectionFileSystem: Sendable {
    var supportsProtection: Bool { get }
    /// Whether anything is at `path`.
    func exists(_ path: String) -> Bool
    func isFolder(_ path: String) -> Bool
    /// Every file and folder inside `folder`, at any depth.
    func contents(of folder: String) throws -> [String]
    func setProtection(_ protection: FileProtection, at path: String) throws
    func protection(at path: String) -> FileProtection?
    func setExcludedFromBackup(at path: String) throws
    func isExcludedFromBackup(at path: String) -> Bool
}

/// Apple's file system.
struct AppleFileSystem: ProtectionFileSystem {
    var supportsProtection: Bool {
        #if os(iOS)
        return true
        #else
        return false
        #endif
    }

    func exists(_ path: String) -> Bool {
        FileManager.default.fileExists(atPath: path)
    }

    func isFolder(_ path: String) -> Bool {
        var folder: ObjCBool = false
        return FileManager.default.fileExists(atPath: path, isDirectory: &folder) && folder.boolValue
    }

    func contents(of folder: String) throws -> [String] {
        let base = URL(fileURLWithPath: folder)
        return try FileManager.default.subpathsOfDirectory(atPath: folder).map { base.appendingPathComponent($0).path }
    }

    func setProtection(_ protection: FileProtection, at path: String) throws {
        #if os(iOS)
        try FileManager.default.setAttributes([.protectionKey: Self.type(protection)], ofItemAtPath: path)
        #endif
    }

    func protection(at path: String) -> FileProtection? {
        #if os(iOS)
        guard let type = (try? FileManager.default.attributesOfItem(atPath: path))?[.protectionKey] as? FileProtectionType
        else { return nil }
        switch type {
        case .complete: return .complete
        case .completeUnlessOpen: return .completeUnlessOpen
        case .completeUntilFirstUserAuthentication: return .completeUntilFirstUserAuthentication
        default: return nil
        }
        #else
        return nil
        #endif
    }

    func setExcludedFromBackup(at path: String) throws {
        var url = URL(fileURLWithPath: path)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try url.setResourceValues(values)
    }

    func isExcludedFromBackup(at path: String) -> Bool {
        (try? URL(fileURLWithPath: path).resourceValues(forKeys: [.isExcludedFromBackupKey]))?.isExcludedFromBackup
            ?? false
    }

    #if os(iOS)
    private static func type(_ protection: FileProtection) -> FileProtectionType {
        switch protection {
        case .complete: return .complete
        case .completeUnlessOpen: return .completeUnlessOpen
        case .completeUntilFirstUserAuthentication: return .completeUntilFirstUserAuthentication
        }
    }
    #endif
}
