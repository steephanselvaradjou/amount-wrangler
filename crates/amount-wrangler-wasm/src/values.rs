//! Between JSON and the core's values. Numbers are text in it: JavaScript's would lose digits.

use amount_wrangler as aw;
use serde_json::{json, Value};

use crate::Wrong;

pub fn notes(notes: &[aw::Note]) -> Value {
    notes.iter().map(|n| json!({ "code": n.code.as_str(), "text": n.text })).collect()
}

fn codes(codes: &[aw::Currency]) -> Vec<&str> {
    codes.iter().map(|c| c.as_str()).collect()
}

pub fn amount(a: &aw::Amount) -> Value {
    json!({
        "low": a.low.to_string(),
        "high": a.high.to_string(),
        "kind": if a.kind == aw::Kind::Percent { "percent" } else { "amount" },
        "currency": a.currency.as_ref().map(|c| c.as_str()),
        "currencyOptions": codes(&a.currency_options),
        "basis": a.basis.as_str(),
        "approximate": a.approximate,
        "quantum": a.quantum.as_ref().map(|q| q.to_string()),
        "confidence": a.confidence,
        "notes": notes(&a.notes),
        "text": a.text,
        "string": a.to_string(),
        "isRange": a.is_range(),
    })
}

pub fn reading(d: &aw::Diagnostic) -> Value {
    json!({
        "text": d.text, "status": d.status.as_str(), "amount": d.amount.as_ref().map(amount),
        "reason": d.reason, "readings": d.readings, "notes": notes(&d.notes),
    })
}

pub fn scale(s: &aw::Scale) -> Value {
    json!({
        "places": s.places, "currency": s.currency.as_ref().map(|c| c.as_str()),
        "currencyOptions": codes(&s.currency_options), "exceptions": s.exceptions, "text": s.text,
    })
}

/// What a setting says, if it is there.
pub fn text_of<'v>(given: &'v Value, name: &str) -> Result<Option<&'v str>, Wrong> {
    match &given[name] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text)),
        other => Err(Wrong::Call(format!("{name} must be text, not {other}"))),
    }
}

/// One of two words.
pub fn one_of(given: &Value, name: &str, first: &str, second: &str) -> Result<Option<bool>, Wrong> {
    match &given[name] {
        Value::Null => Ok(None),
        Value::String(text) if text == first => Ok(Some(true)),
        Value::String(text) if text == second => Ok(Some(false)),
        other => {
            Err(Wrong::Call(format!("{name} must be \"{first}\" or \"{second}\", not {other}")))
        }
    }
}

/// A number as JavaScript prints it: `1234.5`, `1e-7`.
pub fn decimal(value: &Value) -> Result<aw::Decimal, Wrong> {
    let text = value.as_str().unwrap_or("");
    let (digits, places) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    match (digits.parse::<aw::Decimal>(), places.parse::<i32>()) {
        // Written out in full, which a million digits are too many for.
        (Ok(digits), Ok(places)) if places.abs() < 10_000 => Ok(digits.moved(places).shift(0)),
        _ => Err(Wrong::Call(format!("{value} is not a number such as \"-1234.50\""))),
    }
}

pub fn currency(given: &Value, name: &str) -> Result<Option<aw::Currency>, Wrong> {
    Ok(text_of(given, name)?.map(aw::Currency::new).transpose()?)
}

fn currencies(value: &Value) -> Result<Vec<aw::Currency>, Wrong> {
    let codes = value.as_array().into_iter().flatten().filter_map(Value::as_str);
    codes.map(|code| Ok(aw::Currency::new(code)?)).collect()
}

pub fn amount_from(value: &Value) -> Result<aw::Amount, Wrong> {
    let call = |message: &str| Err(Wrong::Call(message.into()));
    if !value.is_object() {
        return call("this takes an Amount: parseAmount reads one from text");
    }
    let (low, high) = (decimal(&value["low"])?, decimal(&value["high"])?);
    if low > high {
        return Err(Wrong::Call(format!("low {low} is above high {high}")));
    }
    let kind = match value["kind"].as_str() {
        Some("percent") => aw::Kind::Percent,
        None | Some("amount") => aw::Kind::Amount,
        _ => return call("kind must be \"amount\" or \"percent\""),
    };
    let basis = match value["basis"].as_str() {
        Some("gross") => aw::Basis::Gross,
        Some("net") => aw::Basis::Net,
        None | Some("unspecified") => aw::Basis::Unspecified,
        _ => return call("basis must be \"gross\", \"net\" or \"unspecified\""),
    };
    let (currency, options) =
        (currency(value, "currency")?, currencies(&value["currencyOptions"])?);
    if currency.is_some() && !options.is_empty() {
        return call("give a currency or its options, not both");
    }
    if kind == aw::Kind::Percent && (currency.is_some() || !options.is_empty()) {
        return call("a percentage has no currency");
    }
    let quantum = &value["quantum"];
    let quantum = if quantum.is_null() { None } else { Some(decimal(quantum)?) };
    let notes = value["notes"].as_array().into_iter().flatten();
    let note = |n: &Value| {
        let code = n["code"].as_str().and_then(aw::NoteCode::new).unwrap_or(aw::NoteCode::Other);
        aw::Note::new(code, n["text"].as_str().unwrap_or(""))
    };
    Ok(aw::Amount {
        high,
        kind,
        currency_options: options,
        basis,
        approximate: value["approximate"] == true,
        quantum,
        confidence: value["confidence"].as_f64().unwrap_or(1.0),
        notes: notes.map(note).collect(),
        text: value["text"].as_str().unwrap_or("").into(),
        ..aw::Amount::of(low, currency)
    })
}

pub fn scale_from(value: &Value) -> Result<aw::Scale, Wrong> {
    let exceptions = value["exceptions"].as_array().into_iter().flatten();
    let places = value["places"].as_u64().filter(|p| *p <= 100);
    Ok(aw::Scale {
        places: places.ok_or(Wrong::Call("places must be a whole number from 0".into()))? as u32,
        currency: currency(value, "currency")?,
        currency_options: currencies(&value["currencyOptions"])?,
        exceptions: exceptions.filter_map(Value::as_str).map(String::from).collect(),
        text: value["text"].as_str().unwrap_or("").into(),
    })
}

pub fn style(given: &Value) -> Result<Option<aw::Style>, Wrong> {
    let indian = one_of(given, "style", "indian", "international")?;
    Ok(indian.map(|yes| if yes { aw::Style::Indian } else { aw::Style::International }))
}

pub fn tolerance(given: &Value, unstated: aw::Unstated) -> Result<aw::Tolerance, Wrong> {
    let max_error = &given["maxError"];
    let max_error = if max_error.is_null() { None } else { Some(decimal(max_error)?) };
    if max_error.as_ref().is_some_and(aw::Decimal::is_negative) {
        return Err(Wrong::Call("maxError must be a number from 0".into()));
    }
    Ok(aw::Tolerance { max_error, unstated })
}
