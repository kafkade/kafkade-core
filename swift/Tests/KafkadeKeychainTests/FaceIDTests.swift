import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Testing

private let testGroup = "test.kafkade.group"

// User Story 2. The iOS Simulator doesn't enforce Face ID (swift/TestHost/Tests/VerifyFirstHosted.swift), so these
// results come from the test double (SC-001); the real Keychain's Face ID items are checked on a device in the pilots.

private let library = LibraryID(bytes: Data(repeating: 9, count: 16))!
private let service = "test.kafkade.face-id"
private let key = Data(repeating: 0x33, count: 32)

@Test func withoutAPasscodeFaceIDItemsAreRefused() {
    #expect(KeychainConformance.problems(in: KeychainDouble(passcodeSet: false), accessGroup: testGroup,
                                            passcodeSet: false) == [])
}

@Test func anEnrolmentChangeMakesOnlyCurrentBiometryItemsUnusable() {
    let keychain = KeychainDouble()
    let current = KeychainItem.vaultKey(library: library, service: service, accessGroup: testGroup, availability: .whileUnlocked,
                                        faceID: .currentBiometry)
    let presence = KeychainItem.databaseKey(library: library, service: service, accessGroup: testGroup, availability: .whileUnlocked,
                                            faceID: .userPresence)
    #expect(keychain.save(key, as: current, replacing: false) == .saved)
    #expect(keychain.save(key, as: presence, replacing: false) == .saved)
    keychain.simulateEnrolmentChange()
    #expect(keychain.read(current, prompt: "Unlock your library") == .noLongerUsable)
    #expect(keychain.read(presence, prompt: "Unlock your library") == .found(key))
    #expect(keychain.delete(current) == .deleted)
    #expect(keychain.read(current, prompt: nil) == .missing)
}

@Test func cancelledAndFailedAreTheirOwnResults() {
    let keychain = KeychainDouble()
    let item = KeychainItem.vaultKey(library: library, service: service, accessGroup: testGroup, availability: .whileUnlocked,
                                     faceID: .userPresence)
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    for result in [ReadResult.cancelled, .authenticationFailed, .notAvailableNow] {
        keychain.failNextRead(with: result)
        #expect(keychain.read(item, prompt: "Unlock your library") == result)
        #expect(keychain.read(item, prompt: "Unlock your library") == .found(key), "only one read fails")
    }
}
