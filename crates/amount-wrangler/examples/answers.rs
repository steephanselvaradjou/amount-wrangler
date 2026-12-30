//! Answers questions given as lines of JSON, so that the answers can be compared with those of
//! the Python library: see scripts/compare.py.
//!
//!     cargo run --release --features cli --example answers < questions.jsonl > answers.jsonl

use std::io::{BufRead, BufWriter, Write};

use amount_wrangler::*;
use serde_json::{json, Value};

fn reader(q: &Value) -> Result<Reader, Error> {
    let mut reader = Reader::new();
    if let Some(header) = q["scale"].as_str() {
        reader = reader.header(header);
    }
    if let Some(code) = q["default_currency"].as_str() {
        reader = reader.default_currency(Currency::new(code)?);
    }
    match q["decimal_mark"].as_str() {
        Some(",") => reader = reader.decimal_mark(DecimalMark::Comma),
        Some(".") => reader = reader.decimal_mark(DecimalMark::Dot),
        _ => {}
    }
    match q["cr"].as_str() {
        Some("crore") => reader = reader.cr(Cr::Crore),
        Some("credit") => reader = reader.cr(Cr::Credit),
        _ => {}
    }
    match q["basis"].as_str() {
        Some("gross") => reader = reader.basis(Basis::Gross),
        Some("net") => reader = reader.basis(Basis::Net),
        _ => {}
    }
    Ok(match q["label"].as_str() {
        Some(label) => reader.row(label),
        None => reader,
    })
}

fn words(notes: &[Note]) -> Vec<&str> {
    notes.iter().map(|n| n.text.as_str()).collect()
}

fn amount(a: &Amount) -> Value {
    json!([
        a.low.to_string(),
        a.high.to_string(),
        a.kind == Kind::Percent,
        a.currency.map(|c| c.to_string()),
        a.currency_options.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
        a.basis.as_str(),
        a.approximate,
        a.quantum.as_ref().map(|q| q.to_string()),
        a.confidence,
        words(&a.notes),
    ])
}

pub fn error(e: Error) -> Value {
    match e {
        Error::Ambiguous { readings, .. } => json!(["unclear", readings]),
        Error::CurrencyMismatch(_) => json!(["currency"]),
        Error::BasisMismatch(_) => json!(["basis"]),
        Error::KindMismatch(_) => json!(["kind"]),
        Error::RangeNotSupported(_) => json!(["range"]),
        Error::NotAnAmount(_) => json!(["refused"]),
        _ => json!(["setting"]),
    }
}

fn reading(r: &Diagnostic) -> Value {
    json!([r.status.as_str(), r.amount.as_ref().map(amount), r.readings])
}

fn places(text: &str, found: &Found) -> [usize; 2] {
    [found.start, found.end].map(|at| text[..at].chars().count())
}

fn how(how: How) -> &'static str {
    match how {
        How::Exact => "exact",
        How::Rounded => "rounded",
        How::MoreDigits => "more digits",
        How::Value => "value",
        How::Currency => "currency",
        How::Basis => "basis",
        How::Kind => "kind",
        How::Range => "range",
        How::TooCoarse => "too coarse",
    }
}

pub fn answer(q: &Value) -> Result<Value, Error> {
    let text = q["text"].as_str().unwrap_or("");
    Ok(match q["ask"].as_str().unwrap_or("") {
        "parse" => amount(&reader(q)?.read(text)?),
        "why" => match reader(q)?.read(text) {
            Ok(a) => json!(["read", words(&a.notes)]),
            Err(e) => json!(["not read", e.to_string()]),
        },
        "header" => match detect_scale(text)? {
            None => Value::Null,
            Some(s) => json!([
                s.places,
                s.currency.map(|c| c.to_string()),
                s.currency_options.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
                s.exceptions,
            ]),
        },
        "find" => {
            let reader = reader(q)?;
            let plain = q["plain"].as_bool() == Some(true);
            let found = if plain { reader.find_numbers(text) } else { reader.find_amounts(text) }?;
            found
                .iter()
                .map(|f| json!([places(text, f), f.text, f.limit, reading(&f.reading)]))
                .collect()
        }
        "check" => {
            let sources = q["sources"].as_array().map(Vec::as_slice).unwrap_or_default();
            let sources = sources.iter().filter_map(|s| parse_amount(s.as_str()?).ok());
            let sources: Vec<Amount> = sources.collect();
            reader(q)?
                .check_text(text, &sources, &Tolerance::default())?
                .iter()
                .map(|c| {
                    json!([places(text, &c.found), c.status.as_str(), c.sources, words(&c.notes)])
                })
                .collect()
        }
        "agree" => {
            let source = parse_amount(q["source"].as_str().unwrap_or(""))?;
            let max_error = q["max_error"].as_str().and_then(|m| m.parse().ok());
            let tolerance = Tolerance { max_error, ..Tolerance::default() };
            let a = agrees(&parse_amount(text)?, &source, &tolerance);
            json!([how(a.how), a.error.map(|e| e.to_string()), words(&a.notes)])
        }
        "add" => {
            let other = parse_amount(q["source"].as_str().unwrap_or(""))?;
            amount(&parse_amount(text)?.add(&other, Unstated::Assume)?)
        }
        "write" => {
            let settings = &q["settings"];
            let currency = q["currency"].as_str().map(Currency::new).transpose()?;
            let value: Decimal = text.parse().map_err(|_| Error::Setting("a number".into()))?;
            json!(format(settings)?.write(&Amount::of(value, currency))?)
        }
        "write again" => json!(parse_amount(text)?.to_string()),
        "column" => column(q)?,
        "choose" => {
            let values = q["values"].as_array().map(Vec::as_slice).unwrap_or_default();
            let values: Vec<Decimal> =
                values.iter().filter_map(|v| v.as_str()?.parse().ok()).collect();
            let style = if q["style"] == "indian" { Style::Indian } else { Style::International };
            let fit = if q["by"] == "middle" { Fit::Middle } else { Fit::Largest };
            json!(choose_unit_for(&values, style, fit, q["names"] == "full")?.as_str())
        }
        "tool" => match tool::call(&q["arguments"]) {
            Ok(answer) => answer,
            Err(wrong) => json!({ "wrong": wrong }),
        },
        "cli" => {
            let arguments = q["arguments"].as_array().map(Vec::as_slice).unwrap_or_default();
            let arguments: Vec<String> =
                arguments.iter().filter_map(|a| a.as_str()).map(String::from).collect();
            let done = cli::run(&arguments);
            json!([done.code, done.out, if done.code == 2 { "" } else { &done.err }])
        }
        other => panic!("cannot answer {other:?}"),
    })
}

fn column(q: &Value) -> Result<Value, Error> {
    let list = |name: &str| q[name].as_array().cloned().unwrap_or_default();
    let cells = list("cells");
    // Numbers as Python prints them, which is as short as they can be.
    let texts: Vec<Option<String>> = cells
        .iter()
        .map(|c| c.as_str().map(String::from).or(c.as_number().map(|n| n.to_string())))
        .collect();
    let cells: Vec<Cell> = cells
        .iter()
        .zip(&texts)
        .map(|(cell, text)| match text {
            None => Cell::Empty,
            Some(text) if cell.is_number() => Cell::Number(text),
            Some(text) => Cell::Text(text),
        })
        .collect();
    let labels = list("labels");
    let labels: Vec<Option<&str>> = labels.iter().map(|l| l.as_str()).collect();
    let mut reader = Reader::new();
    if let Some(header) = q["header"].as_str() {
        reader = reader.header(header);
    }
    let found = reader.read_column(q["name"].as_str(), &cells, &labels)?;
    let shared = match found.currencies(Unstated::Assume) {
        Ok(shared) => json!(shared.iter().map(|c| c.to_string()).collect::<Vec<_>>()),
        Err(e) => error(e),
    };
    let issues = found.issues.iter().map(|i| json!([i.row, i.kind.as_str(), i.reason]));
    Ok(json!({
        "amounts": found.amounts.iter().map(|a| a.as_ref().map(amount)).collect::<Vec<_>>(),
        "issues": issues.collect::<Vec<_>>(),
        "notes": words(&found.notes),
        "blank": found.blank,
        "unread": found.unread(),
        "places": found.scale.map(|s| s.places),
        "shared": shared,
    }))
}

pub fn format(settings: &Value) -> Result<Format, Error> {
    let mut format = Format::new();
    match settings["style"].as_str() {
        Some("indian") => format = format.style(Style::Indian),
        Some(_) => format = format.style(Style::International),
        None => {}
    }
    if let Some(digits) = settings["digits"].as_u64() {
        format = format.digits(digits as u32);
    }
    if let Some(unit) = settings["unit"].as_str() {
        format = format.unit(Unit::new(unit)?);
    }
    if let Some(symbol) = settings["symbol"].as_str() {
        format = format.symbol(symbol);
    }
    if settings["symbol"] == false {
        format = format.symbol("");
    }
    if settings["unit_name"] == false {
        format = format.without_unit_name();
    }
    if settings["rounded_mark"] == false {
        format = format.without_rounded_mark();
    }
    if settings["step_down"] == true {
        format = format.step_down();
    }
    Ok(format)
}

fn main() {
    let mut out = BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("text in UTF-8");
        let q: Value = serde_json::from_str(&line).expect("a line of JSON");
        let answer = answer(&q).unwrap_or_else(|e| json!({ "error": error(e) }));
        writeln!(out, "{answer}").expect("room for the answer");
    }
}
