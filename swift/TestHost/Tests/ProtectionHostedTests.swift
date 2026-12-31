import Foundation
import KafkadeKeychain
import KafkadeProtection
import Testing

#if targetEnvironment(simulator)
let onADevice = false
#else
let onADevice = true
#endif

private func makeLibraryFolder() throws -> URL {
    let fm = FileManager.default
    let base = try fm.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
    let folder = base.appendingPathComponent("kafkade-protection-\(UUID().uuidString)")
    try fm.createDirectory(at: folder, withIntermediateDirectories: true)
    try Data([1]).write(to: folder.appendingPathComponent("library.db"))
    return folder
}

/// User Story 3 on the real file system. The Simulator reports no class back (VerifyFirstHosted.swift), so the
/// read-back is checked only on a device (plan Revision 3).
@Test func protectionAppliesAndExclusionReadsBack() throws {
    let folder = try makeLibraryFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let protector = FileProtector()
    #expect(protector.protect(folder, with: .completeUntilFirstUserAuthentication) == .applied)
    #expect(protector.excludeFromBackup(folder) == .applied)
    try Data([2]).write(to: folder.appendingPathComponent("library.db.kchk"))
    guard case .inspected(let report) = protector.inspect(folder) else {
        Issue.record("the folder must be readable")
        return
    }
    #expect(report.count == 3)
    #expect(report.values.allSatisfy { $0.excludedFromBackup })
}

/// SC-004 on a device: every item, including a file made after the request, reports the class.
@Test(.enabled(if: onADevice, "The Simulator doesn't report protection classes"))
func protectionReadsBackOnADevice() throws {
    let folder = try makeLibraryFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let protector = FileProtector()
    var expected: Set<String> = [folder.path, folder.appendingPathComponent("library.db").path]
    for protection in FileProtection.allCases {
        #expect(protector.protect(folder, with: protection) == .applied)
        let later = folder.appendingPathComponent("later-\(protection)")
        try Data([3]).write(to: later)
        expected.insert(later.path)
        guard case .inspected(let report) = protector.inspect(folder) else {
            Issue.record("the folder must be readable")
            return
        }
        #expect(Set(report.keys.map(\.path)) == expected, "every item must be inspected")
        for (url, inspection) in report {
            #expect(inspection.protection == protection, "\(url.lastPathComponent)")
        }
    }
}

/// On a device, reading a Face ID item asks the person. Run it with someone at the phone: authenticate when asked.
@Test(.enabled(if: onADevice, "The Simulator doesn't enforce Face ID"))
func readingAFaceIDItemAsksThePersonOnADevice() {
    let keychain = SystemKeychain()
    let item = KeychainItem(service: "test.kafkade.device-face-id", name: "key", accessGroup: HostGroups.first, availability: .whileUnlocked,
                            faceID: .userPresence)
    _ = keychain.delete(item)
    defer { _ = keychain.delete(item) }
    #expect(keychain.save(Data(repeating: 5, count: 32), as: item, replacing: false) == .saved)
    #expect(keychain.read(item, prompt: "kafkade-core test: authenticate to pass") == .found(Data(repeating: 5, count: 32)))
}

/// SC-007: a pilot keeps its database key and protects its library with the modules alone.
@Test func aPilotKeepsItsKeyAndProtectsItsLibrary() throws {
    let library = try #require(LibraryID(bytes: Data((0..<16).map { UInt8($0) })))
    let keychain = SystemKeychain()
    let item = KeychainItem.databaseKey(library: library, service: "test.kafkade.sample.\(UUID().uuidString)", accessGroup: HostGroups.first,
                                        availability: .afterFirstUnlock)
    defer { _ = keychain.delete(item) }
    let key = Data(repeating: 0x5a, count: 32)
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    let folder = try makeLibraryFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let protector = FileProtector()
    #expect(protector.protect(folder, with: .completeUntilFirstUserAuthentication) == .applied)
    #expect(protector.excludeFromBackup(folder) == .applied)
    #expect(keychain.read(item, prompt: nil) == .found(key))
    #expect(item.name == "database.000102030405060708090a0b0c0d0e0f")
}

/// Spec 012, M10, on the real file system: a missing path and a file are unreadable, never an empty report.
@Test func aRealUnreadableFolderIsReportedSo() throws {
    let folder = try makeLibraryFolder()
    defer { try? FileManager.default.removeItem(at: folder) }
    let protector = FileProtector()
    #expect(protector.inspect(folder.appendingPathComponent("missing")) == .unreadable(.missing))
    #expect(protector.inspect(folder.appendingPathComponent("library.db")) == .unreadable(.notAFolder))
}
