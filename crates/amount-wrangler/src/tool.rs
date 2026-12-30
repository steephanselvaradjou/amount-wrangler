//! One tool for AI agents: a definition to send and a function to call.
//!
//! The header is an argument because an agent reading a table knows it, and a number without its
//! header is how a figure ends up 1000 times too small.
//!
//! ```
//! use amount_wrangler::tool;
//! use serde_json::json;
//! let answer = tool::call(&json!({"text": "2,871", "header": "(US$ in millions)"})).unwrap();
//! assert_eq!(answer["value"], "2871000000");
//! ```

use serde_json::{json, Map, Value};

use crate::format::{Format, Style};
use crate::numbers::DecimalMark;
use crate::parse::{Cr, Reader};
use crate::text::quoted;
use crate::types::{Amount, Basis, Kind};
use crate::vocab::Currency;

pub const NAME: &str = "parse_amount";

const DESCRIPTION: &str = "Turn one written business amount into its exact full value. Reads \
thousand, million, billion, lakh, crore, bps, brackets for negatives, ranges, and the scale stated \
in a table header. Returns status 'ok' or 'assumed' with the value (check 'notes'), or 'unclear' or \
'refused' with a reason: then ask the user or look for context, and do not guess a value.";

/// The tool, as the APIs of language models take it. The parameters are plain JSON Schema.
pub fn definition() -> Value {
    json!({
        "name": NAME,
        "description": DESCRIPTION,
        "input_schema": {
            "type": "object",
            "properties": properties(),
            "required": ["text"],
            "additionalProperties": false,
        },
    })
}

fn properties() -> Value {
    json!({
        "text": {
            "type": "string",
            "description": "One amount exactly as written: '$2.5M', '48,213.60', '(1,200)', '50-60k'.",
        },
        "header": {
            "type": "string",
            "description": "For a table cell: the table's title, column header or note that states units, copied whole, e.g. '(US$ in millions, except per share data)'.",
        },
        "label": {
            "type": "string",
            "description": "For a table cell: the row's name, e.g. 'Diluted EPS'.",
        },
        "basis": {
            "type": "string", "enum": ["gross", "net"],
            "description": "Only when the source says so. Never guess it.",
        },
        "default_currency": {
            "type": "string",
            "description": "ISO code to use for a bare number, or for $, ¥ or Rs, when it is known.",
        },
        "decimal_mark": {
            "type": "string", "enum": [".", ","],
            "description": "Only when the source shows which it uses: settles '1.234' and '12,50'.",
        },
        "cr": {
            "type": "string", "enum": ["crore", "credit"],
            "description": "Only when the source shows it: what 'Cr' after a number means.",
        },
    })
}

/// What [`call`] answers, as JSON Schema.
pub fn output_schema() -> Value {
    let text = json!({"type": "string"});
    let texts = json!({"type": "array", "items": {"type": "string"}});
    json!({
        "type": "object",
        "properties": {
            "status": {"type": "string", "enum": ["ok", "assumed", "unclear", "refused"]},
            "kind": {"type": "string", "enum": ["amount", "percent"]},
            "value": {"type": "string", "description": "Exact decimal, in full. Absent for a range."},
            "low": text, "high": text,
            "currency": {"type": ["string", "null"]},
            "currency_options": texts,
            "basis": {"type": "string", "enum": ["gross", "net", "unspecified"]},
            "approximate": {"type": "boolean"},
            "indian": {"type": "string", "description": "The amount in lakh and crore."},
            "international": {"type": "string", "description": "The amount in million and billion."},
            "notes": texts,
            "reason": text,
            "readings": texts,
        },
        "required": ["status"],
    })
}

/// Run the tool. Values come back as strings, because JSON numbers lose digits.
///
/// The error is for a call that was malformed; the message says how to fix it.
pub fn call(arguments: &Value) -> Result<Value, String> {
    let known = properties();
    let names: Vec<&str> = known.as_object().into_iter().flatten().map(|(k, _)| &**k).collect();
    let empty = Map::new();
    let given = match arguments {
        Value::Null => &empty,
        Value::Object(given) => given,
        _ => return Err("the arguments must be an object".into()),
    };
    let mut unknown: Vec<&str> =
        given.keys().map(String::as_str).filter(|k| !names.contains(k)).collect();
    unknown.sort_unstable();
    if let Some(first) = unknown.first() {
        return Err(format!("unknown argument {}; use {}", quoted(first), names.join(", ")));
    }
    if given.get("text").is_none_or(Value::is_null) {
        return Err("'text' is required".into());
    }
    let mut settings: Vec<(&str, &str)> = Vec::new();
    for (key, value) in given {
        match value {
            Value::Null => {}
            Value::String(text) => settings.push((key, text)),
            _ => return Err(format!("{} must be a string, as written in the source", quoted(key))),
        }
    }
    let get = |name: &str| settings.iter().find(|s| s.0 == name).map(|s| s.1);
    let choose = |name: &str, first: &str, second: &str| match get(name) {
        None => Ok(None),
        Some(value) if value == first => Ok(Some(true)),
        Some(value) if value == second => Ok(Some(false)),
        _ => Err(format!("{} must be {} or {}", quoted(name), quoted(first), quoted(second))),
    };
    let mut reader = Reader::new();
    if let Some(gross) = choose("basis", "gross", "net")? {
        reader = reader.basis(if gross { Basis::Gross } else { Basis::Net });
    }
    if let Some(dot) = choose("decimal_mark", ".", ",")? {
        reader = reader.decimal_mark(if dot { DecimalMark::Dot } else { DecimalMark::Comma });
    }
    if let Some(crore) = choose("cr", "crore", "credit")? {
        reader = reader.cr(if crore { Cr::Crore } else { Cr::Credit });
    }
    if let Some(code) = get("default_currency") {
        let currency = Currency::new(code);
        let unknown = |_| format!("unknown currency code {}", quoted(code));
        reader = reader.default_currency(currency.map_err(unknown)?);
    }
    if let Some(header) = get("header") {
        reader = reader.header(header);
    }
    if let Some(label) = get("label") {
        reader = reader.row(label);
    }

    let found = reader.diagnose(get("text").unwrap_or(""));
    let mut answer = Map::new();
    answer.insert("status".into(), json!(found.status.as_str()));
    let Some(amount) = &found.amount else {
        answer.insert("reason".into(), json!(found.reason));
        if !found.readings.is_empty() {
            answer.insert("readings".into(), json!(found.readings));
        }
        return Ok(answer.into());
    };
    describe(amount, &mut answer);
    if !found.notes.is_empty() {
        answer
            .insert("notes".into(), json!(found.notes.iter().map(|n| &n.text).collect::<Vec<_>>()));
    }
    Ok(answer.into())
}

fn describe(amount: &Amount, answer: &mut Map<String, Value>) {
    let is_money = amount.kind == Kind::Amount;
    answer.insert("kind".into(), json!(if is_money { "amount" } else { "percent" }));
    if amount.is_range() {
        answer.insert("low".into(), json!(amount.low.to_string()));
        answer.insert("high".into(), json!(amount.high.to_string()));
    } else {
        answer.insert("value".into(), json!(amount.low.to_string()));
    }
    if is_money {
        answer.insert("currency".into(), json!(amount.currency.map(|c| c.to_string())));
        if !amount.currency_options.is_empty() {
            let options: Vec<&str> = amount.currency_options.iter().map(Currency::as_str).collect();
            answer.insert("currency_options".into(), json!(options));
        }
        answer.insert("basis".into(), json!(amount.basis.as_str()));
        for (name, style) in [("indian", Style::Indian), ("international", Style::International)] {
            // Without a unit or a symbol there is no setting that could be wrong.
            let written = Format::new().style(style).write(amount).unwrap_or_default();
            answer.insert(name.into(), json!(written));
        }
    }
    answer.insert("approximate".into(), json!(amount.approximate));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_says_how_to_fix_a_call() {
        let answer = call(&json!({"text": "5L"})).unwrap();
        assert_eq!(answer["readings"], json!(["500000", "5 litres"]));
        assert_eq!(call(&json!({"text": "$5-6 million"})).unwrap()["low"], "5000000");
        assert!(call(&json!({"text": "5%", "header": null})).unwrap().get("currency").is_none());
        for wrong in [
            json!({}),
            json!({"text": 5}),
            json!({"text": "5", "scale": "x"}),
            json!("5"),
            json!({"text": "5", "basis": "nett"}),
            json!({"text": "5", "default_currency": "XXX"}),
        ] {
            assert!(call(&wrong).is_err(), "{wrong}");
        }
        let known = output_schema();
        for text in ["€5 million", "5L", "$5", "5-6k", "5%"] {
            for (key, _) in call(&json!({ "text": text })).unwrap().as_object().unwrap() {
                assert!(known["properties"].get(key).is_some(), "{key}");
            }
        }
    }
}
