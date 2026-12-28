import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Security
import Testing

@Test func theRealKeychainBehavesAsItMust() {
    #expect(KeychainConformance.problems(in: SystemKeychain(), accessGroup: HostGroups.first,
                                            otherAccessGroup: HostGroups.second) == [])
}

/// SC-003: every item saved as device-only reads back in a "this device only" class and not synchronizable.
@Test func savedItemsAreDeviceOnly() {
    let service = "test.kafkade.attributes.\(UUID().uuidString)"
    let cases: [(KeychainItem, CFString)] = [
        (KeychainItem(service: service, name: "a", accessGroup: HostGroups.first, availability: .whileUnlocked),
         kSecAttrAccessibleWhenUnlockedThisDeviceOnly),
        (KeychainItem(service: service, name: "b", accessGroup: HostGroups.first, availability: .afterFirstUnlock),
         kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly),
        (KeychainItem(service: service, name: "c", accessGroup: HostGroups.first, availability: .whileUnlocked, faceID: .userPresence),
         kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly),
        (KeychainItem(service: service, name: "d", accessGroup: HostGroups.first, availability: .afterFirstUnlock, faceID: .currentBiometry),
         kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly),
    ]
    let keychain = SystemKeychain()
    for (item, expected) in cases {
        defer { _ = keychain.delete(item) }
        #expect(keychain.save(Data(repeating: 1, count: 32), as: item, replacing: false) == .saved)
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: item.service,
            kSecAttrAccount as String: item.name,
            kSecUseDataProtectionKeychain as String: true,
            kSecAttrSynchronizable as String: kSecAttrSynchronizableAny,
            kSecReturnAttributes as String: true,
        ]
        var out: CFTypeRef?
        #expect(SecItemCopyMatching(query as CFDictionary, &out) == errSecSuccess)
        let attributes = out as? [String: Any] ?? [:]
        #expect(attributes[kSecAttrAccessible as String] as? String == expected as String, "\(item.name)")
        #expect((attributes[kSecAttrSynchronizable as String] as? NSNumber)?.boolValue != true, "\(item.name)")
    }
}
