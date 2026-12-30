//! The Rust core for JavaScript.
//!
//! Questions and answers are JSON, since both sides read that fast and text is all there is in
//! them. What people call, with its types and documentation, is in `javascript/src`.

mod values;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use amount_wrangler as aw;
use serde_json::{json, Map, Value};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::values::{
    amount, amount_from, decimal, notes, reading, scale, scale_from, style, tolerance,
};

/// Why there is no answer: the core's error, or a question that is wrong in itself.
pub enum Wrong {
    Core(aw::Error),
    Call(String),
}

impl From<aw::Error> for Wrong {
    fn from(error: aw::Error) -> Wrong {
        Wrong::Core(error)
    }
}

type Answer = Result<Value, Wrong>;

/// Answer `question` about `text`. `given` is JSON, or nothing.
///
/// The answer is JSON too, `{"error": ...}` if there is none.
#[wasm_bindgen]
pub fn ask(question: &str, text: &str, given: &str) -> String {
    let answer = match given {
        // Most calls say nothing beside their text, and many say the same as the one before.
        "" => answer(question, text, &Value::Null, given),
        _ => match serde_json::from_str(given) {
            Ok(value) => answer(question, text, &value, given),
            Err(error) => Err(Wrong::Call(error.to_string())),
        },
    };
    match answer {
        Ok(answer) => answer.to_string(),
        Err(Wrong::Core(error)) => {
            let mut out = json!({ "code": error.code(), "message": error.to_string() });
            if let aw::Error::Ambiguous { readings, .. } = &error {
                out["readings"] = json!(readings);
            }
            json!({ "error": out }).to_string()
        }
        Err(Wrong::Call(message)) => {
            json!({ "error": { "code": "setting", "message": message } }).to_string()
        }
    }
}

/// The version of the core, which is that of the package.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

fn answer(question: &str, text: &str, given: &Value, written: &str) -> Answer {
    let text_in = |name: &str| given[name].as_str();
    let is = |name: &str| given[name].as_bool() == Some(true);
    let amounts = |name: &str| -> Result<Vec<aw::Amount>, Wrong> {
        given[name].as_array().into_iter().flatten().map(amount_from).collect()
    };
    let unstated = if is("strict") { aw::Unstated::Refuse } else { aw::Unstated::Assume };
    Ok(match question {
        "parse" => amount(&reader(given, written)?.read(text)?),
        "diagnose" => reading(&reader(given, written)?.diagnose(text)),
        "scale" => aw::detect_scale(text)?.as_ref().map_or(Value::Null, scale),
        "find" => {
            let reader = reader(given, written)?;
            let found = if is("plainNumbers") {
                reader.find_numbers(text)
            } else {
                reader.find_amounts(text)
            };
            let mut place = in_utf16(text);
            found?.into_iter().map(|f| found_amount(f, &mut place)).collect()
        }
        "check" => {
            let sources = amounts("sources")?;
            let settings = given["settings"].clone();
            let key = settings.to_string();
            let reader = reader(&settings, if settings.is_null() { "" } else { &key })?;
            let checked = reader.check_text(text, &sources, &tolerance(given, unstated)?)?;
            let mut place = in_utf16(text);
            let one = |c: aw::Checked| {
                json!({
                    "status": c.status.as_str(), "sources": c.sources, "notes": notes(&c.notes),
                    "found": found_amount(c.found, &mut place),
                })
            };
            checked.into_iter().map(one).collect()
        }
        // Amounts that are there already.
        "amount" => amount(&amount_from(given)?),
        "add" | "subtract" | "compare" => {
            let (a, b) = (amount_from(&given["a"])?, amount_from(&given["b"])?);
            match question {
                "add" => amount(&a.add(&b, unstated)?),
                "subtract" => amount(&a.subtract(&b, unstated)?),
                _ => json!(a.compare(&b, unstated)? as i8),
            }
        }
        "total" => amount(&aw::total(&amounts("amounts")?, unstated)?),
        "equal" => json!(amount_from(&given["a"])? == amount_from(&given["b"])?),
        "to" => json!(amount_from(&given["amount"])?.to(text)?.to_string()),
        "agrees" => {
            let written = amount_from(&given["written"])?;
            let tolerance = tolerance(given, unstated)?;
            let one = |source| {
                let a = aw::agrees(&written, source, &tolerance);
                let error = a.error.as_ref().map(|e| e.to_string());
                let how = how(a.how);
                json!({ "agrees": a.agrees(), "how": how, "error": error, "notes": notes(&a.notes) })
            };
            amounts("sources")?.iter().map(one).collect()
        }
        // Writing.
        "format" => json!(format(given)?.write(&amount_from(&given["amount"])?)?),
        "unit" => {
            let sizes: Result<Vec<aw::Decimal>, Wrong> =
                given["values"].as_array().into_iter().flatten().map(decimal).collect();
            let style = style(given)?.unwrap_or(aw::Style::International);
            let fit =
                if text_in("by") == Some("middle") { aw::Fit::Middle } else { aw::Fit::Largest };
            let full = text_in("names") == Some("full");
            json!(aw::choose_unit_for(&sizes?, style, fit, full)?.as_str())
        }
        "header" => {
            let currency = text_in("currency").map(aw::Currency::new).transpose()?;
            json!(aw::format_header(aw::Unit::new(text)?, currency, text_in("symbol"))?)
        }
        "column" => column(given)?,
        "tool" => match aw::tool::call(given) {
            Ok(answer) => answer,
            Err(message) => return Err(Wrong::Call(message)),
        },
        "tool definition" => {
            json!({ "definition": aw::tool::definition(), "output": aw::tool::output_schema() })
        }
        other => return Err(Wrong::Call(format!("unknown question {other}"))),
    })
}

/// The places as JavaScript counts them, so that `text.slice(start, end)` is the amount.
fn in_utf16(text: &str) -> impl FnMut(usize) -> usize + '_ {
    let (mut bytes, mut units) = (0, 0);
    move |at| {
        if at < bytes {
            (bytes, units) = (0, 0);
        }
        units += text[bytes..at].chars().map(char::len_utf16).sum::<usize>();
        bytes = at;
        units
    }
}

fn found_amount(found: aw::Found, place: &mut impl FnMut(usize) -> usize) -> Value {
    json!({
        "text": found.text, "start": place(found.start), "end": place(found.end),
        "limit": found.limit, "reading": reading(&found.reading),
    })
}

fn how(how: aw::How) -> &'static str {
    match how {
        aw::How::Exact => "exact",
        aw::How::Rounded => "rounded",
        aw::How::MoreDigits => "more digits",
        aw::How::Value => "value",
        aw::How::Currency => "currency",
        aw::How::Basis => "basis",
        aw::How::Kind => "kind",
        aw::How::Range => "range",
        aw::How::TooCoarse => "too coarse",
    }
}

fn format(given: &Value) -> Result<aw::Format, Wrong> {
    let mut format = aw::Format::new();
    if let Some(style) = style(given)? {
        format = format.style(style);
    }
    if let Some(digits) = given["digits"].as_u64() {
        format = format.digits(digits as u32);
    }
    if let Some(unit) = given["unit"].as_str() {
        format = format.unit(aw::Unit::new(unit)?);
    }
    match &given["symbol"] {
        Value::String(symbol) => format = format.symbol(symbol),
        Value::Bool(false) => format = format.symbol(""),
        _ => {}
    }
    if given["unitName"] == false {
        format = format.without_unit_name();
    }
    if given["roundedMark"] == false {
        format = format.without_rounded_mark();
    }
    if given["stepDown"] == true {
        format = format.step_down();
    }
    Ok(format)
}

fn column(given: &Value) -> Answer {
    let list = |name: &str| given[name].as_array().map(Vec::as_slice).unwrap_or_default();
    // A cell is null, text, or a list of one text, which is a number.
    let cells: Vec<aw::Cell> = list("cells")
        .iter()
        .map(|cell| match cell {
            Value::String(text) => aw::Cell::Text(text),
            Value::Array(_) => aw::Cell::Number(cell[0].as_str().unwrap_or("")),
            _ => aw::Cell::Empty,
        })
        .collect();
    let labels: Vec<Option<&str>> = list("labels").iter().map(Value::as_str).collect();
    let settings = given["settings"].clone();
    let key = settings.to_string();
    let reader = reader(&settings, if settings.is_null() { "" } else { &key })?;
    let read = reader.read_column(given["name"].as_str(), &cells, &labels)?;
    let currencies = |unstated| match read.currencies(unstated) {
        Ok(shared) => json!(shared.iter().map(|c| c.as_str()).collect::<Vec<_>>()),
        Err(error) => json!({ "code": error.code(), "message": error.to_string() }),
    };
    let issue =
        |i: &aw::Issue| json!({ "row": i.row, "status": i.kind.as_str(), "reason": i.reason });
    Ok(json!({
        "amounts": read.amounts.iter().map(|a| a.as_ref().map(amount)).collect::<Vec<_>>(),
        "issues": read.issues.iter().map(issue).collect::<Vec<_>>(),
        "notes": notes(&read.notes), "blank": read.blank, "unread": read.unread(),
        "scale": read.scale.as_ref().map(scale),
        "currencies": currencies(aw::Unstated::Assume),
    }))
}

thread_local! {
    /// A reader works its header and label out once, so those in use are kept, by their settings
    /// as they were written.
    static KEPT: RefCell<HashMap<String, Rc<aw::Reader>>> = RefCell::default();
}
const MOST: usize = 4096;

fn reader(given: &Value, written: &str) -> Result<Rc<aw::Reader>, Wrong> {
    if let Some(reader) = KEPT.with_borrow(|kept| kept.get(written).cloned()) {
        return Ok(reader);
    }
    let reader = Rc::new(new_reader(given)?);
    KEPT.with_borrow_mut(|kept| {
        if kept.len() >= MOST {
            kept.clear();
        }
        kept.insert(written.into(), reader.clone());
    });
    Ok(reader)
}

fn new_reader(given: &Value) -> Result<aw::Reader, Wrong> {
    if let Some(label) = given["label"].as_str() {
        // A column has one header and many rows, so the header is worked out once for all.
        let mut column = given.as_object().cloned().unwrap_or_else(Map::new);
        column.remove("label");
        let column = Value::from(column);
        return Ok(reader(&column, &column.to_string())?.row(label));
    }
    let one_of = |name: &str, first: &str, second: &str| match &given[name] {
        Value::Null => Ok(None),
        Value::String(text) if text == first => Ok(Some(true)),
        Value::String(text) if text == second => Ok(Some(false)),
        other => {
            Err(Wrong::Call(format!("{name} must be \"{first}\" or \"{second}\", not {other}")))
        }
    };
    let mut reader = aw::Reader::new();
    reader = match &given["scale"] {
        Value::Null => reader,
        Value::String(header) => reader.header(header),
        known => reader.scale(scale_from(known)?),
    };
    if let Some(gross) = one_of("basis", "gross", "net")? {
        reader = reader.basis(if gross { aw::Basis::Gross } else { aw::Basis::Net });
    }
    if let Some(dot) = one_of("decimalMark", ".", ",")? {
        reader =
            reader.decimal_mark(if dot { aw::DecimalMark::Dot } else { aw::DecimalMark::Comma });
    }
    if let Some(crore) = one_of("cr", "crore", "credit")? {
        reader = reader.cr(if crore { aw::Cr::Crore } else { aw::Cr::Credit });
    }
    if let Some(code) = given["defaultCurrency"].as_str() {
        reader = reader.default_currency(aw::Currency::new(code)?);
    }
    Ok(reader)
}
