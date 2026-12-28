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
