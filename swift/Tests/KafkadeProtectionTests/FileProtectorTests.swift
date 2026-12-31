import Foundation
@testable import KafkadeProtection
import Testing

// User Story 3, with a fake file system: the iOS Simulator doesn't report protection classes back (plan Revision 3),
// so CI proves the logic here, and one run on a device proves Apple's side.

private final class FakeFileSystem: ProtectionFileSystem, @unchecked Sendable {
    let lock = NSLock()
    var supportsProtection = true
    var folders: Set<String>
    var classes: [String: FileProtection] = [:]
    var excluded: Set<String> = []
    var all: [String]
    var failOnPath: String?
    var failListing: Int?

    init(folders: [String], files: [String]) {
        self.folders = Set(folders)
        all = folders + files
    }

    func exists(_ path: String) -> Bool { lock.withLock { all.contains(path) } }
    func isFolder(_ path: String) -> Bool { lock.withLock { folders.contains(path) } }
    func contents(of folder: String) throws -> [String] {
        try lock.withLock {
            if let code = failListing { throw NSError(domain: NSCocoaErrorDomain, code: code) }
            return all.filter { $0.hasPrefix(folder + "/") }.sorted()
        }
    }
    func setProtection(_ protection: FileProtection, at path: String) throws {
        try lock.withLock {
            if path == failOnPath { throw NSError(domain: NSCocoaErrorDomain, code: NSFileWriteNoPermissionError) }
            classes[path] = protection
        }
    }
    func protection(at path: String) -> FileProtection? { lock.withLock { classes[path] } }
    func setExcludedFromBackup(at path: String) throws { _ = lock.withLock { excluded.insert(path) } }
    func isExcludedFromBackup(at path: String) -> Bool { lock.withLock { excluded.contains(path) } }
}

private let folder = "/library"
private let folders = [folder, "/library/sub"]
private let files = ["/library/library.db", "/library/library.db.kchk", "/library/sub/f"]
private let paths = folders + files
private func makeFS() -> FakeFileSystem { FakeFileSystem(folders: folders, files: files) }

/// The report of a folder that must be readable.
private func readable(_ inspection: FolderInspection) -> [URL: Inspection] {
    guard case .inspected(let report) = inspection else {
        Issue.record("expected a report, got \(inspection)")
        return [:]
    }
    return report
}

@Test func everyItemInTheFolderGetsTheClass() {
    for protection in FileProtection.allCases {
        let fs = makeFS()
        let protector = FileProtector(fileSystem: fs)
        #expect(protector.protect(URL(fileURLWithPath: folder), with: protection) == .applied)
        for path in paths { #expect(fs.protection(at: path) == protection, "\(path)") }
        let report = readable(protector.inspect(URL(fileURLWithPath: folder)))
        #expect(report.count == paths.count)
        #expect(report.values.allSatisfy { $0.protection == protection })
    }
}

@Test func aFailurePartWayIsReportedAndRunningAgainFinishes() {
    let fs = makeFS()
    fs.failOnPath = "/library/library.db.kchk"
    let protector = FileProtector(fileSystem: fs)
    #expect(protector.protect(URL(fileURLWithPath: folder), with: .complete) == .failed(NSFileWriteNoPermissionError))
    fs.failOnPath = nil
    #expect(protector.protect(URL(fileURLWithPath: folder), with: .complete) == .applied)
    #expect(paths.allSatisfy { fs.protection(at: $0) == .complete })
}

@Test func withoutProtectionClassesNothingChanges() {
    let fs = makeFS()
    fs.supportsProtection = false
    #expect(FileProtector(fileSystem: fs).protect(URL(fileURLWithPath: folder), with: .complete) == .notSupported)
    #expect(paths.allSatisfy { fs.protection(at: $0) == nil })
}

@Test func excludingTheFolderCoversEverythingInIt() {
    let fs = makeFS()
    let protector = FileProtector(fileSystem: fs)
    #expect(protector.excludeFromBackup(URL(fileURLWithPath: folder)) == .applied)
    #expect(fs.excluded == [folder])
    let report = readable(protector.inspect(URL(fileURLWithPath: folder)))
    #expect(report.count == paths.count && report.values.allSatisfy { $0.excludedFromBackup })
}

@Test func aMissingFolderIsAFailureWithoutAPath() {
    let protector = FileProtector(fileSystem: FakeFileSystem(folders: [], files: []))
    let result = protector.protect(URL(fileURLWithPath: "/missing"), with: .complete)
    #expect(result == .failed(NSFileNoSuchFileError))
    #expect(!String(describing: result).contains("missing"))
}

#if os(macOS)
/// FR-014: macOS has no protection classes, so the real file system says so; backup exclusion still works.
@Test func onMacOSProtectionIsNotSupportedButExclusionWorks() throws {
    let fm = FileManager.default
    let folder = fm.temporaryDirectory.appendingPathComponent("kafkade-protection-\(UUID().uuidString)")
    try fm.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: folder) }
    try Data([1]).write(to: folder.appendingPathComponent("library.db"))
    let protector = FileProtector()
    #expect(protector.protect(folder, with: .complete) == .notSupported)
    #expect(protector.excludeFromBackup(folder) == .applied)
    let report = readable(protector.inspect(folder))
    #expect(report.count == 2)
    #expect(report.values.allSatisfy { $0.excludedFromBackup && $0.protection == nil })
}
#endif

@Test func exclusionIsReadUpToTheFolderAndNoFurther() {
    let fs = FakeFileSystem(folders: ["/library", "/library/sub"], files: ["/library/sub/f"])
    fs.excluded = ["/"]   // above the folder inspected: must not count
    let report = readable(FileProtector(fileSystem: fs).inspect(URL(fileURLWithPath: "/library")))
    #expect(report.count == 3 && report.values.allSatisfy { !$0.excludedFromBackup })
    fs.excluded = ["/library/sub"]
    let inner = readable(FileProtector(fileSystem: fs).inspect(URL(fileURLWithPath: "/library")))
    #expect(inner[URL(fileURLWithPath: "/library/sub/f")]?.excludedFromBackup == true)
    #expect(inner[URL(fileURLWithPath: "/library")]?.excludedFromBackup == false)
}

/// Spec 012, M10: a folder that can't be read is reported as unreadable, with the reason, never as an empty report.
@Test func anUnreadableFolderIsNeverAnEmptyReport() {
    let fs = makeFS()
    let protector = FileProtector(fileSystem: fs)
    #expect(protector.inspect(URL(fileURLWithPath: "/missing")) == .unreadable(.missing))
    #expect(protector.inspect(URL(fileURLWithPath: "/library/library.db")) == .unreadable(.notAFolder))
    fs.failListing = NSFileReadNoPermissionError
    #expect(protector.inspect(URL(fileURLWithPath: folder)) == .unreadable(.failed(NSFileReadNoPermissionError)))
    fs.failListing = nil
    #expect(readable(protector.inspect(URL(fileURLWithPath: folder))).count == paths.count)
}
