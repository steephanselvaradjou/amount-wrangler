//! The answers of the Python library, a sample of those that scripts/compare.py checks.

#[allow(dead_code)]
#[path = "../examples/answers.rs"]
mod answers;

use amount_wrangler::*;
use serde_json::{json, Value};

#[test]
fn gives_the_answers_of_the_python_library() {
    let lines = include_str!("../../../tests/fixtures/answers.jsonl").lines();
    let mut count = 0;
    for line in lines {
        let mut question: Value = serde_json::from_str(line).unwrap();
        let expected = question["answer"].take();
        let given =
            answers::answer(&question).unwrap_or_else(|e| json!({ "error": answers::error(e) }));
        assert_eq!(given, expected, "{question}");
        count += 1;
    }
    assert!(count > 3000);
}

fn cases(text: &str) -> Vec<Value> {
    let cases: Vec<Value> = serde_json::from_str(text).unwrap();
    assert!(cases.len() > 10);
    cases
}

// The cases that every version of the library is held to, copied from the Python repository.

#[test]
fn writes_the_shared_cases() {
    for case in cases(include_str!("../../../tests/fixtures/format.json")) {
        let currency = case["currency"].as_str().map(|code| Currency::new(code).unwrap());
        let value: Decimal = case["value"].as_str().unwrap().parse().unwrap();
        let mut amount = Amount::of(value, currency);
        if case["kind"] == "percent" {
            amount.kind = Kind::Percent;
        }
        let format = answers::format(&case["settings"]).unwrap();
        assert_eq!(format.write(&amount).unwrap(), case["expect"], "{case}");
    }
}

#[test]
fn chooses_the_shared_units() {
    for case in cases(include_str!("../../../tests/fixtures/choose_unit.json")) {
        let currency = case["currency"].as_str().map(|code| Currency::new(code).unwrap());
        let values = case["values"].as_array().unwrap().iter().filter_map(Value::as_str);
        let amounts: Vec<Amount> =
            values.map(|v| Amount::of(v.parse::<Decimal>().unwrap(), currency)).collect();
        let style = case["style"].as_str().map(|style| match style {
            "indian" => Style::Indian,
            _ => Style::International,
        });
        let fit = if case["by"] == "middle" { Fit::Middle } else { Fit::Largest };
        let unit = choose_unit(&amounts, style, fit, case["names"] == "full").unwrap();
        assert_eq!(unit.as_str(), case["expect"], "{case}");
    }
}

#[test]
fn the_specification_lists_every_note_code() {
    let text = include_str!("../../../docs/behaviour-specification.md");
    for code in NoteCode::ALL {
        assert!(text.contains(&format!("\n| `{}` | ", code.as_str())), "{code:?}");
    }
}
