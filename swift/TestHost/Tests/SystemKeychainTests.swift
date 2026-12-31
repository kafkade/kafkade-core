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

/// Spec 011, FR-018 to FR-020: every kind of item exists without a prompt, `list` returns exactly the saved names under
/// their service and group, and deleting each listed name, with an item of any availability, empties it.
@Test func itemsExistAndListWithoutAPromptAndListedNamesDelete() {
    let service = "test.kafkade.list.\(UUID().uuidString)"
    let keychain = SystemKeychain()
    var saved: [String] = []
    for availability in [Availability.whileUnlocked, .afterFirstUnlock] {
        for faceID in [FaceID.notRequired, .userPresence, .currentBiometry] {
            let name = "\(availability)-\(faceID)"
            let item = KeychainItem(service: service, name: name, accessGroup: HostGroups.first,
                                    availability: availability, faceID: faceID)
            #expect(keychain.exists(item) == .missing, "\(name)")
            #expect(keychain.save(Data(repeating: 7, count: 32), as: item, replacing: false) == .saved, "\(name)")
            #expect(keychain.exists(item) == .exists, "\(name): must exist with no prompt")
            saved.append(name)
        }
    }
    let elsewhere = KeychainItem(service: service, name: "elsewhere", accessGroup: HostGroups.second,
                                 availability: .whileUnlocked)
    let otherService = KeychainItem(service: service + ".other", name: "other", accessGroup: HostGroups.first,
                                    availability: .whileUnlocked)
    #expect(keychain.save(Data(repeating: 8, count: 32), as: elsewhere, replacing: false) == .saved)
    #expect(keychain.save(Data(repeating: 9, count: 32), as: otherService, replacing: false) == .saved)
    defer {
        _ = keychain.delete(elsewhere)
        _ = keychain.delete(otherService)
    }

    #expect(keychain.list(service: service, accessGroup: HostGroups.first) == .listed(saved.sorted()))
    #expect(keychain.list(service: service, accessGroup: HostGroups.second) == .listed(["elsewhere"]))
    guard case .listed(let names) = keychain.list(service: service, accessGroup: HostGroups.first) else {
        Issue.record("the list failed")
        return
    }
    for name in names {
        // A delete matches service, name and group only: any availability finds the item.
        let any = KeychainItem(service: service, name: name, accessGroup: HostGroups.first, availability: .whileUnlocked)
        #expect(keychain.delete(any) == .deleted, "\(name)")
    }
    #expect(keychain.list(service: service, accessGroup: HostGroups.first) == .listed([]))
    #expect(keychain.exists(elsewhere) == .exists, "another group's item stays")
    #expect(keychain.exists(otherService) == .exists, "another service's item stays")
}
