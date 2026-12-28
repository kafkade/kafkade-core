#if os(iOS)
import Foundation
import Security
import Testing

// T006 (spec 007, research R8): package tests in the iOS Simulator run without a host app, and the data protection
// Keychain refuses them with errSecMissingEntitlement. Real-Keychain tests therefore run in a hosted test bundle (plan
// Revision 2). If this test starts failing, Apple changed the behaviour and the host may no longer be needed.

@Test func theKeychainRefusesUnhostedPackageTests() {
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "test.kafkade.verify-first",
        kSecAttrAccount as String: "unhosted",
        kSecUseDataProtectionKeychain as String: true,
        kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        kSecValueData as String: Data(repeating: 7, count: 32),
    ]
    #expect(SecItemAdd(query as CFDictionary, nil) == errSecMissingEntitlement)
}
#endif
