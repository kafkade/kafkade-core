import Foundation
@testable import KafkadeKeychain
import Security
import Testing

// FR-007: no failure may be reported as `missing`. A read that finds nothing is "missing" only when a prompt-free
// check confirms the item isn't there.

@Test func onlyAConfirmedAbsenceIsMissing() {
    #expect(SystemKeychain.readResult(status: errSecItemNotFound, probe: errSecItemNotFound) == .missing)
    #expect(SystemKeychain.readResult(status: errSecItemNotFound, probe: errSecSuccess) == .noLongerUsable)
    #expect(SystemKeychain.readResult(status: errSecItemNotFound, probe: errSecInteractionNotAllowed) == .notAvailableNow)
    for failure in [errSecMissingEntitlement, errSecIO, errSecNotAvailable, errSecParam] {
        #expect(SystemKeychain.readResult(status: errSecItemNotFound, probe: failure) == .failed(failure))
    }
    #expect(SystemKeychain.readResult(status: errSecItemNotFound, probe: nil) == .failed(errSecItemNotFound))
}

@Test func otherStatusesHaveTheirOwnResults() {
    #expect(SystemKeychain.readResult(status: errSecInteractionNotAllowed, probe: nil) == .notAvailableNow)
    #expect(SystemKeychain.readResult(status: errSecUserCanceled, probe: nil) == .cancelled)
    #expect(SystemKeychain.readResult(status: errSecAuthFailed, probe: nil) == .authenticationFailed)
    #expect(SystemKeychain.readResult(status: errSecMissingEntitlement, probe: nil) == .failed(errSecMissingEntitlement))
}

// Spec 011, research R6 and R7: asking whether an item exists, and listing, never report a failure as missing or
// empty.

@Test func existsMapsEachStatus() {
    #expect(SystemKeychain.existsResult(status: errSecSuccess) == .exists)
    #expect(SystemKeychain.existsResult(status: errSecItemNotFound) == .missing)
    #expect(SystemKeychain.existsResult(status: errSecInteractionNotAllowed) == .notAvailableNow)
    for failure in [errSecMissingEntitlement, errSecIO, errSecNotAvailable, errSecParam] {
        #expect(SystemKeychain.existsResult(status: failure) == .failed(failure))
    }
}

@Test func listMapsEachStatusAndNeverComesBackShort() {
    let account = kSecAttrAccount as String
    let found = [[account: "b"], [account: "a"]] as CFArray
    #expect(SystemKeychain.listResult(status: errSecSuccess, found: found) == .listed(["a", "b"]))
    #expect(SystemKeychain.listResult(status: errSecItemNotFound, found: nil) == .listed([]))
    #expect(SystemKeychain.listResult(status: errSecInteractionNotAllowed, found: nil) == .notAvailableNow)
    #expect(SystemKeychain.listResult(status: errSecIO, found: nil) == .failed(errSecIO))
    // A name that isn't text fails the whole list, so it is never silently short.
    let unreadable = [[account: "a"], [account: Data([1])]] as CFArray
    #expect(SystemKeychain.listResult(status: errSecSuccess, found: unreadable) == .failed(errSecDecode))
    #expect(SystemKeychain.listResult(status: errSecSuccess, found: nil) == .failed(errSecDecode))
}
