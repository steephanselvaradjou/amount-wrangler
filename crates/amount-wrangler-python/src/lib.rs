//! `amount_wrangler._core`: the Rust core for Python.
//!
//! The rules are in the crate `amount-wrangler`. Here is only what turns Python's values into its
//! values and back. The functions people call, with their documentation, are in
//! `python/amount_wrangler/_api.py`.

mod amount;
mod convert;
mod reader;

use std::collections::HashSet;

use amount_wrangler as aw;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use serde_json::Value;

use crate::amount::{Amount, Scale};
use crate::convert::{decimal, is_strict, notes, raise, setting, text_of, wording, Note, Text};
use crate::reader::{Reading, Settings};

/// What a figure in a text is: its place, its reading and the word that makes it a limit.
type Found = (String, usize, usize, Reading, String);

#[pyfunction]
fn parse(text: Text, settings: Settings) -> PyResult<Amount> {
    settings.reader()?.read(&text.0).map(Amount::from).map_err(raise)
}

#[pyfunction]
fn diagnose(text: Text, settings: Settings) -> PyResult<Reading> {
    Ok(settings.reader()?.diagnose(&text.0).into())
}

#[pyfunction]
fn detect_scale(text: Text) -> PyResult<Option<Scale>> {
    Ok(aw::detect_scale(&text.0).map_err(raise)?.map(Scale::from))
}

/// The places as Python counts them, in characters. They come in order.
fn in_characters(text: &str) -> impl FnMut(usize) -> usize + '_ {
    let (mut bytes, mut characters) = (0, 0);
    let plain = text.is_ascii();
    move |at| {
        if plain {
            return at;
        }
        if at < bytes {
            (bytes, characters) = (0, 0);
        }
        characters += text[bytes..at].chars().count();
        bytes = at;
        characters
    }
}

fn found(found: aw::Found, place: &mut impl FnMut(usize) -> usize) -> Found {
    let (start, end) = (place(found.start), place(found.end));
    (found.text, start, end, found.reading.into(), found.limit)
}

#[pyfunction]
fn find(py: Python<'_>, text: Text, settings: Settings, plain: bool) -> PyResult<Vec<Found>> {
    let reader = settings.reader()?;
    let all =
        py.detach(
            || {
                if plain {
                    reader.find_numbers(&text.0)
                } else {
                    reader.find_amounts(&text.0)
                }
            },
        );
    let mut place = in_characters(&text.0);
    Ok(all.map_err(raise)?.into_iter().map(|f| found(f, &mut place)).collect())
}

fn tolerance(py: Python<'_>, max_error: Option<Bound<'_, PyAny>>) -> PyResult<aw::Tolerance> {
    let max_error = max_error.map(|e| decimal(&e, "max_error")).transpose()?;
    Ok(aw::Tolerance { max_error, unstated: is_strict(py)? })
}

/// The figure, whether a source has it, which ones, and the notes.
type Checked = (Found, &'static str, Vec<usize>, Vec<Note>);

#[pyfunction]
fn check(
    py: Python<'_>,
    text: Text,
    sources: Vec<PyRef<'_, Amount>>,
    settings: Settings,
    max_error: Option<Bound<'_, PyAny>>,
) -> PyResult<Vec<Checked>> {
    let tolerance = tolerance(py, max_error)?;
    let sources: Vec<&aw::Amount> = sources.iter().map(|s| &s.inner).collect();
    let reader = settings.reader()?;
    let all = py.detach(|| reader.check_text(&text.0, sources, &tolerance)).map_err(raise)?;
    let mut place = in_characters(&text.0);
    let answer =
        |c: aw::Checked| (found(c.found, &mut place), c.status.as_str(), c.sources, notes(c.notes));
    Ok(all.into_iter().map(answer).collect())
}

/// Whether they agree, how, how far off, and the notes.
type Agreement<'py> = (bool, &'static str, Option<Bound<'py, PyAny>>, Bound<'py, PyTuple>);

#[pyfunction]
fn agree<'py>(
    py: Python<'py>,
    written: PyRef<'_, Amount>,
    source: PyRef<'_, Amount>,
    max_error: Option<Bound<'_, PyAny>>,
) -> PyResult<Agreement<'py>> {
    let answer = aw::agrees(&written.inner, &source.inner, &tolerance(py, max_error)?);
    let how = answer.how.as_str();
    let error = answer.error.as_ref().map(|e| convert::to_python(py, e)).transpose()?;
    Ok((answer.agrees(), how, error, PyTuple::new(py, notes(answer.notes))?))
}

fn style_of(style: Option<&str>) -> PyResult<Option<aw::Style>> {
    Ok(match style {
        None => None,
        Some("indian") => Some(aw::Style::Indian),
        Some("international") => Some(aw::Style::International),
        Some(other) => return Err(setting(format!("unknown style {other}"))),
    })
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn write(
    amount: PyRef<'_, Amount>,
    style: Option<&str>,
    digits: Option<u32>,
    unit: Option<&str>,
    symbol: Option<&str>,
    unit_name: bool,
    rounded_mark: bool,
    step_down: bool,
) -> PyResult<String> {
    let mut format = aw::Format::new();
    if let Some(style) = style_of(style)? {
        format = format.style(style);
    }
    if let Some(digits) = digits {
        format = format.digits(digits);
    }
    if let Some(unit) = unit {
        format = format.unit(aw::Unit::new(unit).map_err(raise)?);
    }
    if let Some(symbol) = symbol {
        format = format.symbol(symbol);
    }
    if !unit_name {
        format = format.without_unit_name();
    }
    if !rounded_mark {
        format = format.without_rounded_mark();
    }
    if step_down {
        format = format.step_down();
    }
    format.write(&amount.inner).map_err(raise)
}

#[pyfunction]
fn choose_unit(
    sizes: Vec<Bound<'_, PyAny>>,
    style: &str,
    middle: bool,
    full_names: bool,
) -> PyResult<&'static str> {
    let sizes: PyResult<Vec<_>> = sizes.iter().map(|s| decimal(s, "value")).collect();
    let style = style_of(Some(style))?.unwrap_or(aw::Style::International);
    let fit = if middle { aw::Fit::Middle } else { aw::Fit::Largest };
    Ok(aw::choose_unit_for(&sizes?, style, fit, full_names).map_err(raise)?.as_str())
}

#[pyfunction]
fn format_header(unit: &str, currency: Option<&str>, symbol: Option<&str>) -> PyResult<String> {
    let unit = aw::Unit::new(unit).map_err(raise)?;
    let currency = currency.map(aw::Currency::new).transpose().map_err(raise)?;
    aw::format_header(unit, currency, symbol).map_err(raise)
}

/// The amounts, the issues (row, status, reason), the notes, how many are blank, and the scale.
type Column =
    (Vec<Option<Amount>>, Vec<(usize, &'static str, String)>, Vec<Note>, usize, Option<Scale>);

/// A cell is None, text, or a tuple of one text, which is a number.
#[derive(FromPyObject)]
enum Cell {
    Text(Text),
    Number((String,)),
}

#[pyfunction]
fn read_column(
    py: Python<'_>,
    name: Option<Text>,
    cells: Vec<Option<Cell>>,
    labels: Vec<Option<Text>>,
    settings: Settings,
) -> PyResult<Column> {
    let cells: Vec<aw::Cell> = cells
        .iter()
        .map(|cell| match cell {
            None => aw::Cell::Empty,
            Some(Cell::Text(text)) => aw::Cell::Text(&text.0),
            Some(Cell::Number((text,))) => aw::Cell::Number(text),
        })
        .collect();
    let labels: Vec<Option<&str>> = labels.iter().map(|l| l.as_ref().map(|l| &*l.0)).collect();
    let name = name.as_ref().map(|n| &*n.0);
    let reader = settings.reader()?;
    let column = py.detach(|| reader.read_column(name, &cells, &labels)).map_err(raise)?;
    Ok((
        column.amounts.into_iter().map(|a| a.map(Amount::from)).collect(),
        column.issues.into_iter().map(|i| (i.row, i.kind.as_str(), wording(i.reason))).collect(),
        notes(column.notes),
        column.blank,
        column.scale.map(Scale::from),
    ))
}

/// The currencies that all amounts can be. `names` are what the rows are called in an error.
#[pyfunction]
fn one_meaning(
    py: Python<'_>,
    amounts: Vec<PyRef<'_, Amount>>,
    names: Vec<String>,
) -> PyResult<Vec<String>> {
    let amounts: Vec<Option<aw::Amount>> = amounts.iter().map(|a| Some(a.inner.clone())).collect();
    let name = |i: usize| names.get(i).cloned().unwrap_or_default();
    let shared = aw::one_meaning(&amounts, name, is_strict(py)?).map_err(raise)?;
    Ok(shared.iter().map(|c| c.to_string()).collect())
}

#[pyfunction]
fn total(py: Python<'_>, amounts: Vec<PyRef<'_, Amount>>, stacklevel: i32) -> PyResult<Amount> {
    let Some((first, rest)) = amounts.split_first() else {
        return Err(raise(aw::total(&[], aw::Unstated::Assume).unwrap_err()));
    };
    let mut sum = first.inner.clone();
    // Kept aside: each step would copy and search them all.
    let mut notes = std::mem::take(&mut sum.notes);
    let mut known: HashSet<aw::Note> = notes.iter().cloned().collect();
    for amount in rest {
        sum = amount::combine(py, &sum, &amount.inner, true, stacklevel)?;
        notes.extend(sum.notes.drain(..).filter(|note| known.insert(note.clone())));
    }
    Ok(aw::Amount { notes, ..sum }.into())
}

#[pyfunction]
fn tool_definitions() -> String {
    Value::from(aw::tool::definitions()).to_string()
}

#[pyfunction]
fn tool_output_schema(name: &str) -> Option<String> {
    aw::tool::output_schema_of(name).map(|schema| schema.to_string())
}

fn in_pythons_words(answer: Value) -> Value {
    match answer {
        Value::String(text) => wording(text).into(),
        Value::Array(all) => all.into_iter().map(in_pythons_words).collect(),
        Value::Object(all) => all.into_iter().map(|(k, v)| (k, in_pythons_words(v))).collect(),
        other => other,
    }
}

/// The answer as JSON, or what is wrong with the call.
#[pyfunction]
fn tool_run(name: &str, arguments: Text) -> PyResult<(bool, String)> {
    let arguments = serde_json::from_str(&arguments.0).map_err(|e| setting(e.to_string()))?;
    Ok(match aw::tool::run(name, &arguments) {
        Ok(answer) => (true, in_pythons_words(answer).to_string()),
        Err(wrong) => (false, wrong),
    })
}

/// What the command line prints, on which of its two ways out, and its exit code.
#[pyfunction]
fn command_line(arguments: Vec<Text>) -> (String, String, i32) {
    let arguments: Vec<String> = arguments.into_iter().map(|a| a.0).collect();
    let done = aw::cli::run(&arguments);
    (done.out, done.err, done.code)
}

#[pyfunction]
fn exponent_of(name: &str) -> Option<i32> {
    aw::exponent_of(name)
}

/// The code in capitals. A ValueError if ISO 4217 does not have it.
#[pyfunction]
fn currency_code(code: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(text_of(code).and_then(|c| aw::Currency::new(&c).map_err(raise))?.to_string())
}

/// The version as Python writes it: 0.5.0b1 for 0.5.0-beta.1.
fn version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    version.replace("-alpha.", "a").replace("-beta.", "b").replace("-rc.", "rc")
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", version())?;
    m.add_class::<Amount>()?;
    m.add_class::<Scale>()?;
    for function in [
        wrap_pyfunction!(parse, m)?,
        wrap_pyfunction!(diagnose, m)?,
        wrap_pyfunction!(detect_scale, m)?,
        wrap_pyfunction!(find, m)?,
        wrap_pyfunction!(check, m)?,
        wrap_pyfunction!(agree, m)?,
        wrap_pyfunction!(write, m)?,
        wrap_pyfunction!(choose_unit, m)?,
        wrap_pyfunction!(format_header, m)?,
        wrap_pyfunction!(read_column, m)?,
        wrap_pyfunction!(one_meaning, m)?,
        wrap_pyfunction!(total, m)?,
        wrap_pyfunction!(tool_definitions, m)?,
        wrap_pyfunction!(tool_output_schema, m)?,
        wrap_pyfunction!(tool_run, m)?,
        wrap_pyfunction!(command_line, m)?,
        wrap_pyfunction!(exponent_of, m)?,
        wrap_pyfunction!(currency_code, m)?,
    ] {
        m.add_function(function)?;
    }
    Ok(())
}
