import KafkadeRehearsal
import XCTest

final class KafkadeRehearsalTests: XCTestCase {
    func testDoesNothingButExist() {
        XCTAssertEqual(KafkadeRehearsal.purpose, "rehearsal")
    }
}
