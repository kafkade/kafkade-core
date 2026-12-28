import Foundation
import LocalAuthentication
import Security
import Testing

// T007 and T008 (spec 007, research R2, R4, R5): what the iOS Simulator does, pinned. If one of these fails after an
// Xcode update, the plan's notes on what the Simulator can and can't prove need checking again. The Simulator-only
// ones are skipped on a device, where Apple behaves differently on purpose.

private let service = "test.kafkade.verify-first"

private func base(_ name: String) -> [String: Any] {
    [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: service,
        kSecAttrAccount as String: name,
        kSecUseDataProtectionKeychain as String: true,
        kSecAttrSynchronizable as String: false,
        kSecAttrAccessGroup as String: HostGroups.first,
    ]
}

private func withoutUI() -> LAContext {
    let context = LAContext()
    context.interactionNotAllowed = true
    return context
}

/// The Simulator saves Face ID items and hands them over with no prompt, even with no face enrolled. So cancelled,
/// failed and "no longer usable" can't be caused here; the test double covers them (SC-001).
@Test(.enabled(if: !onADevice, "Simulator behaviour"))
func theSimulatorDoesntEnforceFaceID() throws {
    var biometryError: NSError?
    #expect(!LAContext().canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &biometryError))
    #expect(biometryError?.code == LAError.biometryNotEnrolled.rawValue)
    for flags in [SecAccessControlCreateFlags.userPresence, .biometryCurrentSet] {
        let name = "face-id-\(flags.rawValue)"
        SecItemDelete(base(name) as CFDictionary)
        defer { SecItemDelete(base(name) as CFDictionary) }
        let access = try #require(
            SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, flags, nil))
        var add = base(name)
        add[kSecValueData as String] = Data(repeating: 7, count: 32)
        add[kSecAttrAccessControl as String] = access
        #expect(SecItemAdd(add as CFDictionary, nil) == errSecSuccess)
        var read = base(name)
        read[kSecReturnData as String] = true
        read[kSecUseAuthenticationContext as String] = withoutUI()
        var out: CFTypeRef?
        #expect(SecItemCopyMatching(read as CFDictionary, &out) == errSecSuccess)
    }
}

/// An update can give an existing item new bytes and new protection in one step, which `replacing: true` relies on.
@Test func anUpdateChangesBytesAndProtectionTogether() throws {
    let name = "update"
    SecItemDelete(base(name) as CFDictionary)
    defer { SecItemDelete(base(name) as CFDictionary) }
    var add = base(name)
    add[kSecValueData as String] = Data([1])
    add[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    #expect(SecItemAdd(add as CFDictionary, nil) == errSecSuccess)
    let access = try #require(
        SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .userPresence, nil))
    let changes: [String: Any] = [kSecValueData as String: Data([2]), kSecAttrAccessControl as String: access]
    #expect(SecItemUpdate(base(name) as CFDictionary, changes as CFDictionary) == errSecSuccess)
    var read = base(name)
    read[kSecReturnAttributes as String] = true
    read[kSecUseAuthenticationContext as String] = withoutUI()
    var out: CFTypeRef?
    #expect(SecItemCopyMatching(read as CFDictionary, &out) == errSecSuccess)
    let accessible = (out as? [String: Any])?[kSecAttrAccessible as String] as? String
    #expect(accessible == (kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly as String))
}

/// The Simulator accepts a file protection class but reports none back, for folders and files alike. So SC-004 can't
/// be proved here (plan Revision 3).
@Test(.enabled(if: !onADevice, "Simulator behaviour"))
func theSimulatorDoesntRecordFileProtection() throws {
    let fm = FileManager.default
    let folder = fm.temporaryDirectory.appendingPathComponent("verify-first-\(UUID().uuidString)")
    try fm.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: folder) }
    try fm.setAttributes([.protectionKey: FileProtectionType.complete], ofItemAtPath: folder.path)
    try Data([1]).write(to: folder.appendingPathComponent("file"))
    #expect(try fm.attributesOfItem(atPath: folder.path)[.protectionKey] == nil)
    #expect(try fm.attributesOfItem(atPath: folder.appendingPathComponent("file").path)[.protectionKey] == nil)
}

/// Excluding a folder from backups marks the folder; files inside it don't report it themselves.
@Test func backupExclusionMarksOnlyTheFolder() throws {
    let fm = FileManager.default
    var folder = fm.temporaryDirectory.appendingPathComponent("verify-first-\(UUID().uuidString)")
    try fm.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? fm.removeItem(at: folder) }
    try Data([1]).write(to: folder.appendingPathComponent("file"))
    var values = URLResourceValues()
    values.isExcludedFromBackup = true
    try folder.setResourceValues(values)
    #expect(try folder.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true)
    let file = folder.appendingPathComponent("file")
    #expect(try file.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == false)
}
