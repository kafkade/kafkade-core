//! User Story 5 (spec 008): the vector helper reads a file, routes every case, and fails a case that wasn't fully
//! checked (FR-020). The vector files here are made up.

use kafkade_testkit::vectors::{Route, VectorError, VectorFile};
use serde_json::json;

const FORMAT: &str = "made-up vectors";

fn file(cases: serde_json::Value) -> String {
    json!({ "format": FORMAT, "format_version": 0, "note": "made up", "cases": cases }).to_string()
}

fn two_cases() -> String {
    file(json!([
        { "id": "add/1", "op": "add", "input": { "a": 1, "b": 2 }, "expect": { "sum": 3 } },
        { "id": "add/refused", "op": "add", "input": { "a": "x", "b": 2 }, "expect": { "error": "NotANumber" } },
        { "id": "make/1", "op": "make", "random": "00ff", "input": { "n": 1 }, "expect": { "out": "00ff" } }
    ]))
}

fn add(case: &kafkade_testkit::vectors::Case<'_>) -> Result<(), String> {
    let input = case.input();
    let Some(a) = input["a"].as_i64() else {
        return if case.expect()["error"] == "NotANumber" {
            Ok(())
        } else {
            Err("expected a refusal".into())
        };
    };
    let sum = a + input["b"].as_i64().unwrap();
    if case.expect()["sum"] == sum {
        Ok(())
    } else {
        Err(format!("found {sum}"))
    }
}

#[test]
fn files_are_refused_unless_well_formed() {
    let refused = |text: &str| VectorFile::parse(text, FORMAT, 0).unwrap_err();
    assert_eq!(refused("not json"), VectorError::NotJson);
    assert_eq!(refused("{}"), VectorError::NoTopLevel);
    assert_eq!(
        VectorFile::parse(&two_cases(), "another format", 0).unwrap_err(),
        VectorError::WrongFormat
    );
    assert_eq!(
        VectorFile::parse(&two_cases(), FORMAT, 1).unwrap_err(),
        VectorError::WrongVersion
    );
    assert_eq!(refused(&file(json!([]))), VectorError::NoCases);
    let case = json!({ "id": "a", "op": "x", "input": {}, "expect": {} });
    assert_eq!(
        refused(&file(json!([case, case]))),
        VectorError::RepeatedId("a".into())
    );
    for bad in [
        json!({ "op": "x", "input": {}, "expect": {} }),
        json!({ "id": "a", "input": {}, "expect": {} }),
        json!({ "id": "a", "op": "x", "expect": {} }),
        json!({ "id": "a", "op": "x", "input": {} }),
        json!({ "id": "a", "op": "x", "input": {}, "expect": {}, "extra": 1 }),
    ] {
        assert!(matches!(
            refused(&file(json!([bad]))),
            VectorError::BadCase { index: 0, .. }
        ));
    }
    assert_eq!(
        VectorFile::load("/no/such/made-up/file.json", FORMAT, 0).unwrap_err(),
        VectorError::Unreadable
    );
}

#[test]
fn every_case_is_run_or_routed_elsewhere() {
    let vectors = VectorFile::parse(&two_cases(), FORMAT, 0).unwrap();
    let ran = vectors.run(
        |case| {
            if case.has_random() {
                Route::Elsewhere("needs fixed random bytes")
            } else {
                Route::Run
            }
        },
        add,
    );
    assert_eq!(ran.ran, ["add/1", "add/refused"]);
    assert_eq!(ran.elsewhere, ["make/1"]);
}

#[test]
fn an_unread_expected_field_fails_the_case() {
    let vectors = VectorFile::parse(
        &file(json!([
            { "id": "a", "op": "x", "input": {}, "expect": { "out": 1, "also": 2 } }
        ])),
        FORMAT,
        0,
    )
    .unwrap();
    let failures = vectors
        .try_run(
            |_| Route::Run,
            |case| {
                let _ = &case.expect()["out"];
                Ok(())
            },
        )
        .unwrap_err();
    assert_eq!(failures, ["a: expect.also was never read"]);
}

#[test]
fn an_unread_input_field_fails_unless_the_case_expects_a_refusal() {
    let vectors = VectorFile::parse(
        &file(json!([
            { "id": "ok", "op": "x", "input": { "a": 1, "b": 2 }, "expect": { "out": 1 } },
            { "id": "refused", "op": "x", "input": { "a": 1, "b": 2 }, "expect": { "error": "No" } }
        ])),
        FORMAT,
        0,
    )
    .unwrap();
    let failures = vectors
        .try_run(
            |_| Route::Run,
            |case| {
                let _ = &case.input()["a"];
                let _ = case.expect().all();
                Ok(())
            },
        )
        .unwrap_err();
    assert_eq!(failures, ["ok: input.b was never read"]);
}

#[test]
fn a_route_elsewhere_needs_a_reason_and_failures_come_together() {
    let vectors = VectorFile::parse(&two_cases(), FORMAT, 0).unwrap();
    let failures = vectors
        .try_run(
            |case| {
                if case.has_random() {
                    Route::Elsewhere(" ")
                } else {
                    Route::Run
                }
            },
            |case| {
                if case.id() == "add/1" {
                    panic!("made-up panic");
                }
                Err("made-up error".into())
            },
        )
        .unwrap_err();
    assert_eq!(
        failures,
        [
            "add/1: panicked: made-up panic",
            "add/refused: made-up error",
            "make/1: routed elsewhere without a reason",
        ]
    );
}

#[test]
fn a_case_changed_on_purpose_fails_by_its_id() {
    let changed = two_cases().replace("\"sum\":3", "\"sum\":4");
    let vectors = VectorFile::parse(&changed, FORMAT, 0).unwrap();
    let failures = vectors
        .try_run(
            |case| {
                if case.has_random() {
                    Route::Elsewhere("needs fixed random bytes")
                } else {
                    Route::Run
                }
            },
            add,
        )
        .unwrap_err();
    assert_eq!(failures, ["add/1: found 3"]);
}
