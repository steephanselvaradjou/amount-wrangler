//! Tools for AI agents: definitions to send and a function to call.
//!
//! [`NAME`] reads one amount, [`FIND`] the amounts in a text, and [`CHECK`] says which figures of a
//! text its sources have. The header is an argument because an agent reading a table knows it, and a number without its
//! header is how a figure ends up 1000 times too small.
//!
//! ```
//! use amount_wrangler::tool;
//! use serde_json::json;
//! let answer = tool::call(&json!({"text": "2,871", "header": "(US$ in millions)"})).unwrap();
//! assert_eq!(answer["value"], "2871000000");
//!
//! let call = json!({"text": "Sales were €4.2 million, up 9%.", "sources": ["€4,213,870"]});
//! let checked = tool::run(tool::CHECK, &call).unwrap();
//! assert_eq!(checked["figures"][0]["status"], "ok");
//! assert_eq!(checked["figures"][1]["status"], "missing");
//! ```

use serde_json::{json, Map, Value};

use crate::agree::Tolerance;
use crate::format::{Format, Style};
use crate::note::Note;
use crate::numbers::DecimalMark;
use crate::parse::{Cr, Diagnostic, Reader};
use crate::text::quoted;
use crate::types::{Amount, Basis, Kind};
use crate::vocab::Currency;

/// The tool that reads one amount.
pub const NAME: &str = "parse_amount";
/// The tool that finds the amounts in a text.
pub const FIND: &str = "find_amounts";
/// The tool that checks the figures of a text against its sources.
pub const CHECK: &str = "check_text";

const DESCRIPTION: &str = "Turn one written business amount into its exact full value. Reads \
thousand, million, billion, lakh, crore, bps, brackets for negatives, ranges, and the scale stated \
in a table header. Returns status 'ok' or 'assumed' with the value (check 'notes'), or 'unclear' or \
'refused' with a reason: then ask the user or look for context, and do not guess a value.";

const FIND_DESCRIPTION: &str = "Find every amount of money and percentage in a text, with its \
exact full value. Each has a status: 'ok' or 'assumed' with the value (check 'notes'), or 'unclear' \
or 'refused' with a reason: do not guess a value for those. 'limit' is set where a word such as \
'over' makes it a limit and not the amount itself. Plain numbers and dates are left out.";

const CHECK_DESCRIPTION: &str = "Check a text that was written from data: for every amount and \
percentage in it, whether one of the sources has it, exactly or rounded to the digits written. Use \
it on your own draft before you give it to the user. 'missing' means that no source has the figure, \
and 'unclear' that it cannot be read or that its source says it otherwise, such as with another sign: \
correct those, or say where they come from. Plain numbers, such as '1,200 customers', are not checked.";

/// The tool [`NAME`], as the APIs of language models take it. The parameters are plain JSON Schema.
pub fn definition() -> Value {
    defined(NAME, DESCRIPTION)
}

/// All the tools.
pub fn definitions() -> Vec<Value> {
    vec![definition(), defined(FIND, FIND_DESCRIPTION), defined(CHECK, CHECK_DESCRIPTION)]
}

fn defined(name: &str, description: &str) -> Value {
    let required = if name == CHECK { json!(["text", "sources"]) } else { json!(["text"]) };
    json!({
        "name": name,
        "description": description,
        "input_schema": {
            "type": "object",
            "properties": properties(name),
            "required": required,
            "additionalProperties": false,
        },
    })
}

fn properties(name: &str) -> Map<String, Value> {
    let mut all = Map::new();
    let mut add = |key: &str, value: Value| all.insert(key.into(), value);
    let text = |description: &str| json!({ "type": "string", "description": description });
    if name == NAME {
        add(
            "text",
            text("One amount exactly as written: '$2.5M', '48,213.60', '(1,200)', '50-60k'."),
        );
        add("header", text("For a table cell: the table's title, column header or note that states units, copied whole, e.g. '(US$ in millions, except per share data)'."));
        add("label", text("For a table cell: the row's name, e.g. 'Diluted EPS'."));
        add(
            "basis",
            json!({
                "type": "string", "enum": ["gross", "net"],
                "description": "Only when the source says so. Never guess it.",
            }),
        );
    } else {
        add("text", text("The text, as it is written."));
        if name == CHECK {
            add(
                "sources",
                json!({
                    "type": "array", "items": {"type": "string"},
                    "description": "The figures the text was written from, each with its scale and currency: '€4,213,870', 'US$2.5bn', '12.4%'.",
                }),
            );
        }
        add("header", text("Only for a text that states the unit of its amounts once, copied whole, e.g. '(dollars in millions)'."));
    }
    add(
        "default_currency",
        text("ISO code to use for a bare number, or for $, ¥ or Rs, when it is known."),
    );
    add(
        "decimal_mark",
        json!({
            "type": "string", "enum": [".", ","],
            "description": "Only when the source shows which it uses: settles '1.234' and '12,50'.",
        }),
    );
    add(
        "cr",
        json!({
            "type": "string", "enum": ["crore", "credit"],
            "description": "Only when the source shows it: what 'Cr' after a number means.",
        }),
    );
    all
}

/// What [`call`] answers, as JSON Schema.
pub fn output_schema() -> Value {
    json!({ "type": "object", "properties": answers(), "required": ["status"] })
}

fn answers() -> Map<String, Value> {
    let text = json!({"type": "string"});
    let texts = json!({"type": "array", "items": {"type": "string"}});
    let all = json!({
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
    });
    if let Value::Object(all) = all {
        all
    } else {
        Map::new()
    }
}

/// What [`run`] answers for the tool `name`, as JSON Schema. None if there is no such tool.
pub fn output_schema_of(name: &str) -> Option<Value> {
    let mut one = answers();
    one.insert("text".into(), json!({"type": "string", "description": "As it is written."}));
    let limit = "The word that makes it a limit, as in 'over 5 million'.";
    one.insert("limit".into(), json!({ "type": "string", "description": limit }));
    let list = match name {
        NAME => return Some(output_schema()),
        FIND => "amounts",
        CHECK => {
            one.insert(
                "status".into(),
                json!({"type": "string", "enum": ["ok", "assumed", "missing", "unclear"]}),
            );
            one.insert("sources".into(), json!({
                "type": "array", "items": {"type": "integer"},
                "description": "The places in 'sources', from 0, of those that have it, the best one first.",
            }));
            "figures"
        }
        _ => return None,
    };
    let item = json!({ "type": "object", "properties": one, "required": ["text", "status"] });
    Some(json!({
        "type": "object",
        "properties": { list: { "type": "array", "items": item } },
        "required": [list],
    }))
}

/// Run the tool [`NAME`]. Values come back as strings, because JSON numbers lose digits.
///
/// The error is for a call that was malformed; the message says how to fix it.
pub fn call(arguments: &Value) -> Result<Value, String> {
    run(NAME, arguments)
}

/// Run one of the tools, as [`call`] does.
pub fn run(name: &str, arguments: &Value) -> Result<Value, String> {
    if ![NAME, FIND, CHECK].contains(&name) {
        return Err(format!("unknown tool {}; there are {NAME}, {FIND} and {CHECK}", quoted(name)));
    }
    let given = Given::new(name, arguments)?;
    let reader = given.reader()?;
    let text = given.get("text").unwrap_or("");
    if name == NAME {
        let mut answer = Map::new();
        answer_for(&reader.diagnose(text), &mut answer);
        return Ok(answer.into());
    }
    let mut all: Vec<Value> = Vec::new();
    if name == FIND {
        for found in reader.find_amounts(text).map_err(|e| e.to_string())? {
            let mut answer = Map::new();
            answer.insert("text".into(), json!(found.text));
            answer_for(&found.reading, &mut answer);
            if !found.limit.is_empty() {
                answer.insert("limit".into(), json!(found.limit));
            }
            all.push(answer.into());
        }
        return Ok(json!({ "amounts": all }));
    }
    let sources = given.sources()?;
    let checked = reader.check_text(text, &sources, &Tolerance::default());
    for one in checked.map_err(|e| e.to_string())? {
        let mut answer = Map::new();
        answer.insert("text".into(), json!(one.found.text));
        answer_for(&one.found.reading, &mut answer);
        // Those of the check have the others in them.
        for key in ["notes", "reason"] {
            answer.shift_remove(key);
        }
        answer.insert("status".into(), json!(one.status.as_str()));
        answer.insert("sources".into(), json!(one.sources));
        if !one.found.limit.is_empty() {
            answer.insert("limit".into(), json!(one.found.limit));
        }
        if !one.notes.is_empty() {
            answer.insert("notes".into(), words(&one.notes));
        }
        all.push(answer.into());
    }
    Ok(json!({ "figures": all }))
}

/// The arguments of a call, of which each is text, but for the sources.
struct Given<'a> {
    texts: Vec<(&'a str, &'a str)>,
    sources: Vec<&'a str>,
}

impl<'a> Given<'a> {
    fn new(name: &str, arguments: &'a Value) -> Result<Given<'a>, String> {
        let known = properties(name);
        let mut given = Given { texts: Vec::new(), sources: Vec::new() };
        let arguments = match arguments {
            Value::Null => None,
            Value::Object(arguments) => Some(arguments),
            _ => return Err("the arguments must be an object".into()),
        };
        let arguments = || arguments.into_iter().flatten();
        if let Some(first) = arguments().map(|a| a.0).filter(|k| !known.contains_key(*k)).min() {
            let names: Vec<&str> = known.keys().map(String::as_str).collect();
            return Err(format!("unknown argument {}; use {}", quoted(first), names.join(", ")));
        }
        let has = |name: &str| arguments().any(|(key, value)| key == name && !value.is_null());
        if !has("text") {
            return Err("'text' is required".into());
        }
        if name == CHECK && !has("sources") {
            return Err("'sources' is required: the figures that the text was written from".into());
        }
        for (key, value) in arguments() {
            match value {
                Value::Null => {}
                Value::Array(all) if key == "sources" => {
                    for one in all {
                        let text = one.as_str().ok_or("each of 'sources' must be a string")?;
                        given.sources.push(text);
                    }
                }
                _ if key == "sources" => return Err("'sources' must be a list of strings".into()),
                Value::String(text) => given.texts.push((key, text)),
                _ => {
                    let key = quoted(key);
                    return Err(format!("{key} must be a string, as written in the source"));
                }
            }
        }
        Ok(given)
    }

    fn get(&self, name: &str) -> Option<&'a str> {
        self.texts.iter().find(|s| s.0 == name).map(|s| s.1)
    }

    /// A setting that is one of two words.
    fn choose(&self, name: &str, first: &str, second: &str) -> Result<Option<bool>, String> {
        match self.get(name) {
            None => Ok(None),
            Some(value) if value == first => Ok(Some(true)),
            Some(value) if value == second => Ok(Some(false)),
            _ => Err(format!("{} must be {} or {}", quoted(name), quoted(first), quoted(second))),
        }
    }

    fn reader(&self) -> Result<Reader, String> {
        let mut reader = self.plain_reader()?;
        if let Some(header) = self.get("header") {
            reader = reader.header(header);
        }
        if let Some(label) = self.get("label") {
            reader = reader.row(label);
        }
        Ok(reader)
    }

    /// Without the header, which is not that of the sources.
    fn plain_reader(&self) -> Result<Reader, String> {
        let mut reader = Reader::new();
        if let Some(gross) = self.choose("basis", "gross", "net")? {
            reader = reader.basis(if gross { Basis::Gross } else { Basis::Net });
        }
        if let Some(dot) = self.choose("decimal_mark", ".", ",")? {
            reader = reader.decimal_mark(if dot { DecimalMark::Dot } else { DecimalMark::Comma });
        }
        if let Some(crore) = self.choose("cr", "crore", "credit")? {
            reader = reader.cr(if crore { Cr::Crore } else { Cr::Credit });
        }
        if let Some(code) = self.get("default_currency") {
            let currency = Currency::new(code);
            let unknown = |_| format!("unknown currency code {}", quoted(code));
            reader = reader.default_currency(currency.map_err(unknown)?);
        }
        Ok(reader)
    }

    fn sources(&self) -> Result<Vec<Amount>, String> {
        let reader = self.plain_reader()?;
        let one = |text: &&str| {
            // Left out, it would make a figure that is right look made up.
            let wrong =
                |e| format!("the source {} cannot be read, so correct it: {e}", quoted(text));
            reader.read(text).map_err(wrong)
        };
        self.sources.iter().map(one).collect()
    }
}

fn words(notes: &[Note]) -> Value {
    notes.iter().map(|n| n.text.as_str()).collect()
}

fn answer_for(found: &Diagnostic, answer: &mut Map<String, Value>) {
    answer.insert("status".into(), json!(found.status.as_str()));
    let Some(amount) = &found.amount else {
        answer.insert("reason".into(), json!(found.reason));
        if !found.readings.is_empty() {
            answer.insert("readings".into(), json!(found.readings));
        }
        return;
    };
    describe(amount, answer);
    if !found.notes.is_empty() {
        answer.insert("notes".into(), words(&found.notes));
    }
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
    #[test]
    fn finds_and_checks() {
        let text = "Sales were over €4.2 million, a loss of 9%, or 5L.";
        let found = run(FIND, &json!({ "text": text })).unwrap();
        assert_eq!(found["amounts"][0]["value"], "4200000");
        assert_eq!(found["amounts"][0]["limit"], "over");
        let call = json!({"text": text, "sources": ["€4,200,000", "9%"], "header": null});
        let checked = run(CHECK, &call).unwrap();
        assert_eq!(checked["figures"][0]["sources"], json!([0]));
        assert_eq!(checked["figures"][1]["status"], "assumed");
        for (name, answer, list) in [(FIND, found, "amounts"), (CHECK, checked, "figures")] {
            let known = output_schema_of(name).unwrap();
            let known = &known["properties"][list]["items"]["properties"];
            for one in answer[list].as_array().unwrap() {
                let status = &one["status"];
                assert!(known["status"]["enum"].as_array().unwrap().contains(status), "{status}");
                assert!(one.as_object().unwrap().keys().all(|key| known.get(key).is_some()));
            }
        }
        for (name, wrong) in [
            (CHECK, json!({"text": "5%"})),
            (CHECK, json!({"text": "5%", "sources": "5%"})),
            (CHECK, json!({"text": "5%", "sources": [5]})),
            (CHECK, json!({"text": "5%", "sources": ["5L"]})),
            (FIND, json!({"text": "5%", "label": "x"})),
            (FIND, json!({"text": "5%", "header": "x"})),
            ("other", json!({"text": "5%"})),
        ] {
            assert!(run(name, &wrong).is_err(), "{name} {wrong}");
        }
        let names: Vec<Value> = definitions().iter().map(|d| d["name"].clone()).collect();
        assert_eq!(names, [NAME, FIND, CHECK]);
    }
}
