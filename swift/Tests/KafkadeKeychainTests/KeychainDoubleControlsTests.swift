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

// Spec 011, User Story 5: whether an item exists, and an app's items listed, without a prompt.

@Test func theDoubleSaysWhetherAnItemExistsWithoutReadingIt() {
    let keychain = KeychainDouble()
    #expect(keychain.exists(item) == .missing)
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    #expect(keychain.exists(item) == .exists)
    let elsewhere = KeychainItem(service: item.service, name: item.name, accessGroup: "TEAM.group.other",
                                 availability: .afterFirstUnlock)
    #expect(keychain.exists(elsewhere) == .missing)
    #expect(keychain.delete(item) == .deleted)
    #expect(keychain.exists(item) == .missing)
}

@Test func anItemNoLongerUsableStillExistsAndIsListed() {
    let keychain = KeychainDouble()
    let biometric = KeychainItem(service: item.service, name: "biometric", accessGroup: testGroup,
                                 availability: .whileUnlocked, faceID: .currentBiometry)
    #expect(keychain.save(key, as: biometric, replacing: false) == .saved)
    keychain.simulateEnrolmentChange()
    #expect(keychain.read(biometric, prompt: nil) == .noLongerUsable)
    #expect(keychain.exists(biometric) == .exists)
    #expect(keychain.list(service: item.service, accessGroup: testGroup) == .listed(["biometric"]))
}

@Test func theDoubleListsOneServiceAndGroupSorted() {
    let keychain = KeychainDouble()
    for name in ["b", "a", "c"] {
        let named = KeychainItem(service: item.service, name: name, accessGroup: testGroup, availability: .whileUnlocked)
        #expect(keychain.save(key, as: named, replacing: false) == .saved)
    }
    let otherService = KeychainItem(service: item.service + ".other", name: "z", accessGroup: testGroup,
                                    availability: .whileUnlocked)
    let otherGroup = KeychainItem(service: item.service, name: "y", accessGroup: "TEAM.group.other",
                                  availability: .whileUnlocked)
    #expect(keychain.save(key, as: otherService, replacing: false) == .saved)
    #expect(keychain.save(key, as: otherGroup, replacing: false) == .saved)
    #expect(keychain.list(service: item.service, accessGroup: testGroup) == .listed(["a", "b", "c"]))
    #expect(keychain.list(service: "test.kafkade.unknown", accessGroup: testGroup) == .listed([]))
    #expect(keychain.list(service: "", accessGroup: testGroup) == .failed(errSecParam))
    #expect(keychain.list(service: item.service, accessGroup: "") == .failed(errSecParam))
}

@Test func existsAndListResultsCanBeMadeToHappenOnce() {
    let keychain = KeychainDouble()
    #expect(keychain.save(key, as: item, replacing: false) == .saved)
    for result: ExistsResult in [.missing, .notAvailableNow, .failed(errSecIO)] {
        keychain.failNextExists(with: result)
        #expect(keychain.exists(item) == result)
        #expect(keychain.exists(item) == .exists)
    }
    for result: ListResult in [.listed([]), .notAvailableNow, .failed(errSecIO)] {
        keychain.failNextList(with: result)
        #expect(keychain.list(service: item.service, accessGroup: testGroup) == result)
        #expect(keychain.list(service: item.service, accessGroup: testGroup) == .listed(["key"]))
    }
}
