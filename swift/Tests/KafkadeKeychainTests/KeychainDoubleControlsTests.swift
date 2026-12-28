import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Security
import Testing

private let testGroup = "test.kafkade.group"

// User Story 5: an app's tests can make the double return each failure, once.

private let item = KeychainItem(service: "test.kafkade.controls", name: "key", accessGroup: testGroup, availability: .afterFirstUnlock)
private let key = Data(repeating: 0x44, count: 32)

@Test func everyReadResultCanBeMadeToHappenOnce() {
    let keychain = KeychainDouble()
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    let results: [ReadResult] = [.missing, .notAvailableNow, .cancelled, .authenticationFailed, .noLongerUsable,
                                 .failed(errSecInteractionNotAllowed), .found(Data([1]))]
    for result in results {
        keychain.failNextRead(with: result)
        #expect(keychain.read(item, prompt: nil) == result)
        #expect(keychain.read(item, prompt: nil) == .found(key))
    }
}

@Test func aFailedSaveOrDeleteChangesNothing() {
    let keychain = KeychainDouble()
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    keychain.failNextSave(with: .failed(errSecIO))
    #expect(keychain.save(Data([9]), as: item, replacing: true) == .failed(errSecIO))
    #expect(keychain.read(item, prompt: nil) == .found(key))
    keychain.failNextDelete(with: .failed(errSecIO))
    #expect(keychain.delete(item) == .failed(errSecIO))
    #expect(keychain.read(item, prompt: nil) == .found(key))
    #expect(keychain.delete(item) == .deleted)
}

@Test func itemsAreKeptApartByAccessGroup() {
    let keychain = KeychainDouble()
    let grouped = KeychainItem(service: item.service, name: item.name, accessGroup: "TEAM.group.test",
                               availability: .afterFirstUnlock)
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    #expect(keychain.read(grouped, prompt: nil) == .missing)
}
