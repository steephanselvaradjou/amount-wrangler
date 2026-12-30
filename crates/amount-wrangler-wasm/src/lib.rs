//! The Rust core for JavaScript.
//!
//! Questions and answers are JSON, since both sides read that fast and text is all there is in
//! them. What people call, with its types and documentation, is in `javascript/src`.

mod values;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use amount_wrangler as aw;
use serde::Serialize;
use serde_json::{json, Map, Value};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::values::{
    amount, amount_from, currency, decimal, notes, one_of, reading, reading_in, scale, scale_from,
    style, text_of, tolerance, Amount, Note, Reading, Scale,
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

/// The answer as JSON.
type Answer = Result<String, Wrong>;

/// Answer `question` about `text`. `given` is JSON, or nothing.
///
/// The answer is JSON too, `{"error": ...}` if there is none.
#[wasm_bindgen]
pub fn ask(question: &str, text: &str, given: &str) -> String {
    match answer(question, text, given) {
        Ok(answer) => answer,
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

fn json_of(value: impl Serialize) -> String {
    serde_json::to_string(&value).unwrap_or_default()
}

fn parsed(written: &str) -> Result<Value, Wrong> {
    // Most calls say nothing beside their text.
    if written.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(written).map_err(|error| Wrong::Call(error.to_string()))
}

fn answer(question: &str, text: &str, written: &str) -> Answer {
    // What is asked for every cell of a table, nearly always with the settings of the one before.
    match question {
        "parse" => return Ok(json_of(amount(&reader_of(written)?.read(text)?))),
        "diagnose" => return Ok(json_of(reading(&reader_of(written)?.diagnose(text)))),
        _ => {}
    }
    let given = &parsed(written)?;
    let is = |name: &str| given[name].as_bool() == Some(true);
    let amounts = |name: &str| -> Result<Vec<aw::Amount>, Wrong> {
        given[name].as_array().into_iter().flatten().map(amount_from).collect()
    };
    let unstated = if is("strict") { aw::Unstated::Refuse } else { aw::Unstated::Assume };
    Ok(match question {
        "scale" => json_of(aw::detect_scale(text)?.as_ref().map(scale)),
        "find" => {
            let reader = reader(given, written)?;
            let found = if is("plainNumbers") {
                reader.find_numbers(text)
            } else {
                reader.find_amounts(text)
            };
            let mut place = in_utf16(text);
            let found = found?;
            json_of(found.iter().map(|f| found_amount(f, &mut place)).collect::<Vec<_>>())
        }
        // Those of the checks that follow. Many texts are checked with the same ones, so
        // JavaScript hands them over only when they are others than the last time.
        "sources" => {
            let read: Result<Vec<_>, _> =
                given.as_array().into_iter().flatten().map(amount_from).collect();
            SOURCES.set(Rc::new(read?));
            json_of(())
        }
        "check" => {
            let sources = SOURCES.with_borrow(Rc::clone);
            let settings = given["settings"].clone();
            let key = settings.to_string();
            let reader = reader(&settings, if settings.is_null() { "" } else { &key })?;
            let checked = reader.check_text(text, sources.iter(), &tolerance(given, unstated)?)?;
            let mut place = in_utf16(text);
            let one = |c| checked_amount(c, &mut place);
            json_of(checked.iter().map(one).collect::<Vec<_>>())
        }
        // Amounts that are there already.
        "amount" => json_of(amount(&amount_from(given)?)),
        "text" => json_of(amount_from(given)?.to_string()),
        "add" | "subtract" | "compare" => {
            let (a, b) = (amount_from(&given["a"])?, amount_from(&given["b"])?);
            match question {
                "add" => json_of(amount(&a.add(&b, unstated)?)),
                "subtract" => json_of(amount(&a.subtract(&b, unstated)?)),
                _ => json_of(a.compare(&b, unstated)? as i8),
            }
        }
        "total" => json_of(amount(&aw::total(&amounts("amounts")?, unstated)?)),
        "equal" => json_of(amount_from(&given["a"])? == amount_from(&given["b"])?),
        "to" => json_of(amount_from(&given["amount"])?.to(text)?.to_string()),
        "agrees" => {
            let written = amount_from(&given["written"])?;
            let tolerance = tolerance(given, unstated)?;
            let one = |source| {
                let a = aw::agrees(&written, source, &tolerance);
                let error = a.error.as_ref().map(|e| e.to_string());
                let how = a.how.as_str();
                json!({ "agrees": a.agrees(), "how": how, "error": error, "notes": notes(&a.notes) })
            };
            if given["sources"].is_array() {
                json_of(amounts("sources")?.iter().map(one).collect::<Vec<_>>())
            } else {
                json_of(SOURCES.with_borrow(Rc::clone).iter().map(one).collect::<Vec<_>>())
            }
        }
        // Writing.
        "format" => json_of(format(given)?.write(&amount_from(&given["amount"])?)?),
        "unit" => {
            let one = |value: &Value| match value {
                Value::Object(_) => amount_from(value),
                _ => Ok(aw::Amount::of(decimal(value)?, None)),
            };
            let values: Result<Vec<aw::Amount>, Wrong> =
                given["values"].as_array().into_iter().flatten().map(one).collect();
            let middle = one_of(given, "by", "middle", "largest")? == Some(true);
            let fit = if middle { aw::Fit::Middle } else { aw::Fit::Largest };
            let full = one_of(given, "names", "full", "short")? == Some(true);
            json_of(aw::choose_unit(&values?, style(given)?, fit, full)?.as_str())
        }
        "header" => {
            let (currency, symbol) = (currency(given, "currency")?, text_of(given, "symbol")?);
            json_of(aw::format_header(aw::Unit::new(text)?, currency, symbol)?)
        }
        "column" => column(given, unstated)?,
        "tool" => match aw::tool::run(text, given) {
            Ok(answer) => json_of(answer),
            Err(message) => return Err(Wrong::Call(message)),
        },
        "tools" => {
            let one = |definition: Value| {
                let output = definition["name"].as_str().and_then(aw::tool::output_schema_of);
                json!({ "definition": definition, "output": output })
            };
            json_of(aw::tool::definitions().into_iter().map(one).collect::<Vec<_>>())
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

#[derive(Serialize)]
struct Found<'a> {
    text: &'a str,
    start: usize,
    end: usize,
    limit: &'a str,
    /// Without its text if it is the one above.
    reading: Reading<'a>,
}

fn found_amount<'a>(found: &'a aw::Found, place: &mut impl FnMut(usize) -> usize) -> Found<'a> {
    Found {
        text: &found.text,
        start: place(found.start),
        end: place(found.end),
        limit: &found.limit,
        reading: reading_in(&found.reading, Some(&found.text)),
    }
}

#[derive(Serialize)]
struct Checked<'a> {
    status: &'static str,
    sources: &'a [usize],
    notes: Vec<Note<'a>>,
    found: Found<'a>,
}

fn checked_amount<'a>(
    checked: &'a aw::Checked,
    place: &mut impl FnMut(usize) -> usize,
) -> Checked<'a> {
    Checked {
        status: checked.status.as_str(),
        sources: &checked.sources,
        notes: notes(&checked.notes),
        found: found_amount(&checked.found, place),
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
    if let Some(unit) = text_of(given, "unit")? {
        format = format.unit(aw::Unit::new(unit)?);
    }
    match &given["symbol"] {
        Value::String(symbol) => format = format.symbol(symbol),
        Value::Bool(false) => format = format.symbol(""),
        Value::Null => {}
        other => return Err(Wrong::Call(format!("symbol must be a mark or false, not {other}"))),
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

fn column(given: &Value, unstated: aw::Unstated) -> Answer {
    let list = |name: &str| given[name].as_array().map(Vec::as_slice).unwrap_or_default();
    // A cell is null, text, or a list of one text, which is a number. JavaScript prints 1e-7.
    let numbers: Vec<Option<String>> =
        list("cells").iter().map(|cell| Some(decimal(cell.get(0)?).ok()?.to_string())).collect();
    let cells: Vec<aw::Cell> = list("cells")
        .iter()
        .zip(&numbers)
        .map(|(cell, number)| match (cell, number) {
            (Value::String(text), _) => aw::Cell::Text(text),
            (_, Some(number)) => aw::Cell::Number(number),
            (Value::Array(_), _) => aw::Cell::Number(cell[0].as_str().unwrap_or("")),
            _ => aw::Cell::Empty,
        })
        .collect();
    let labels: Vec<Option<&str>> = list("labels").iter().map(Value::as_str).collect();
    let settings = given["settings"].clone();
    let key = settings.to_string();
    let reader = reader(&settings, if settings.is_null() { "" } else { &key })?;
    let read = reader.read_column(text_of(given, "name")?, &cells, &labels)?;
    let currencies = match read.currencies(unstated) {
        Ok(shared) => json!(shared.iter().map(|c| c.as_str()).collect::<Vec<_>>()),
        Err(error) => json!({ "code": error.code(), "message": error.to_string() }),
    };
    Ok(json_of(Column {
        amounts: read.amounts.iter().map(|a| a.as_ref().map(amount)).collect(),
        issues: read.issues.iter().map(issue).collect(),
        notes: notes(&read.notes),
        blank: read.blank,
        unread: read.unread(),
        scale: read.scale.as_ref().map(scale),
        currencies,
    }))
}

#[derive(Serialize)]
struct Issue<'a> {
    row: usize,
    status: &'static str,
    reason: &'a str,
}

fn issue(issue: &aw::Issue) -> Issue<'_> {
    Issue { row: issue.row, status: issue.kind.as_str(), reason: &issue.reason }
}

#[derive(Serialize)]
struct Column<'a> {
    amounts: Vec<Option<Amount<'a>>>,
    issues: Vec<Issue<'a>>,
    notes: Vec<Note<'a>>,
    blank: usize,
    unread: usize,
    scale: Option<Scale<'a>>,
    /// Those that the cells share, or why they share none.
    currencies: Value,
}

thread_local! {
    static SOURCES: RefCell<Rc<Vec<aw::Amount>>> = RefCell::default();
    /// A reader works its header and label out once, so those in use are kept, by their settings
    /// as they were written.
    static KEPT: RefCell<HashMap<String, Rc<aw::Reader>>> = RefCell::default();
}
const MOST: usize = 4096;
/// Longer than any header and label that are read, in bytes. What is refused is not kept.
const LONGEST: usize = 12_000;

fn kept(written: &str) -> Option<Rc<aw::Reader>> {
    KEPT.with_borrow(|kept| kept.get(written).cloned())
}

/// The reader for settings that need not be parsed if it is there.
fn reader_of(written: &str) -> Result<Rc<aw::Reader>, Wrong> {
    match kept(written) {
        Some(reader) => Ok(reader),
        None => reader(&parsed(written)?, written),
    }
}

fn reader(given: &Value, written: &str) -> Result<Rc<aw::Reader>, Wrong> {
    if let Some(reader) = kept(written) {
        return Ok(reader);
    }
    let reader = Rc::new(new_reader(given)?);
    if written.len() > LONGEST {
        return Ok(reader);
    }
    KEPT.with_borrow_mut(|kept| {
        if kept.len() >= MOST {
            kept.clear();
        }
        kept.insert(written.into(), reader.clone());
    });
    Ok(reader)
}

fn new_reader(given: &Value) -> Result<aw::Reader, Wrong> {
    if let Some(label) = text_of(given, "label")? {
        // A column has one header and many rows, so the header is worked out once for all.
        let mut column = given.as_object().cloned().unwrap_or_else(Map::new);
        column.remove("label");
        let column = Value::from(column);
        return Ok(reader(&column, &column.to_string())?.row(label));
    }
    let mut reader = aw::Reader::new();
    reader = match &given["scale"] {
        Value::Null => reader,
        Value::String(header) => reader.header(header),
        known @ Value::Object(_) => reader.scale(scale_from(known)?),
        other => return Err(Wrong::Call(format!("scale must be a header, not {other}"))),
    };
    if let Some(gross) = one_of(given, "basis", "gross", "net")? {
        reader = reader.basis(if gross { aw::Basis::Gross } else { aw::Basis::Net });
    }
    if let Some(dot) = one_of(given, "decimalMark", ".", ",")? {
        reader =
            reader.decimal_mark(if dot { aw::DecimalMark::Dot } else { aw::DecimalMark::Comma });
    }
    if let Some(crore) = one_of(given, "cr", "crore", "credit")? {
        reader = reader.cr(if crore { aw::Cr::Crore } else { aw::Cr::Credit });
    }
    if let Some(code) = currency(given, "defaultCurrency")? {
        reader = reader.default_currency(code);
    }
    Ok(reader)
}
