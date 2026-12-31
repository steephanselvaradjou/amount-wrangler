//! Between Python's values and the core's.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::sync::{Mutex, PoisonError};

use amount_wrangler as aw;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyFloat, PyInt, PyString, PyTuple};

/// A class or an object of Python's, looked up once.
macro_rules! python {
    ($name:ident, $module:literal, $attribute:literal) => {
        pub fn $name(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
            static HELD: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
            let held = HELD.get_or_try_init(py, || {
                PyResult::Ok(py.import($module)?.getattr($attribute)?.unbind())
            })?;
            Ok(held.bind(py))
        }
    };
}
python!(decimal_class, "decimal", "Decimal");
python!(kind_class, "amount_wrangler._types", "Kind");
python!(basis_class, "amount_wrangler._types", "Basis");
python!(strict_variable, "amount_wrangler._types", "STRICT");
python!(note_class, "amount_wrangler._types", "Note");
python!(warning_class, "amount_wrangler._types", "UnspecifiedWarning");

/// Text that Python gave. Half a surrogate pair, which Rust's text cannot hold, is one "�".
pub struct Text(pub String);

impl<'py> FromPyObject<'_, 'py> for Text {
    type Error = PyErr;

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Text> {
        text_of(&object).map(Text)
    }
}

pub fn text_of(object: &Bound<'_, PyAny>) -> PyResult<String> {
    let text = object.cast::<PyString>()?;
    if let Ok(text) = text.to_str() {
        return Ok(text.into());
    }
    let bytes = text.call_method1("encode", ("utf-16-le", "surrogatepass"))?;
    bytes.call_method1("decode", ("utf-16-le", "replace"))?.extract()
}

/// Messages name a setting as Python writes it.
pub fn wording(message: String) -> String {
    /// Each starts with "pass " or "say ". Of two that start alike, the longer one is first.
    const PYTHONS: [(&str, &str); 6] = [
        ("pass the row's name to check", "pass label= to check"),
        ("pass it as the header if that covers", "pass scale if that covers"),
        (
            "pass a decimal mark, \".\" or \",\", if it is one",
            "pass decimal_mark=\".\" or \",\" if it is one",
        ),
        ("pass a decimal mark, \".\" or \",\"", "pass decimal_mark=\".\" or \",\""),
        ("pass \",\" as the decimal mark if", "pass decimal_mark=\",\" if"),
        ("say which it is", "pass cr=\"crore\" or cr=\"credit\""),
    ];
    let bytes = message.as_bytes();
    let mut out = String::new();
    // Up to where the message is in `out`, and up to where it was looked at.
    let (mut done, mut at) = (0, 0);
    while let Some(next) = bytes[at..].iter().position(|b| matches!(b, b'p' | b's')) {
        at += next;
        let known = PYTHONS.iter().find(|(core, _)| bytes[at..].starts_with(core.as_bytes()));
        let Some((core, python)) = known else {
            at += 1;
            continue;
        };
        out.push_str(&message[done..at]);
        out.push_str(python);
        at += core.len();
        done = at;
    }
    if done == 0 {
        return message;
    }
    out.push_str(&message[done..]);
    out
}

/// A note as Python has it: text with a code.
pub struct Note(aw::Note);

impl<'py> IntoPyObject<'py> for Note {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        /// The last note of each kind: the cells of a column nearly all have the same.
        static LAST: Mutex<BTreeMap<&str, (String, Py<PyAny>)>> = Mutex::new(BTreeMap::new());
        let last = || LAST.lock().unwrap_or_else(PoisonError::into_inner);
        let (code, text) = (self.0.code.as_str(), self.0.text);
        if let Some((_, note)) = last().get(code).filter(|(known, _)| *known == text) {
            return Ok(note.bind(py).clone());
        }
        let note = note_class(py)?.call1((wording(text.clone()), code))?;
        let before = last().insert(code, (text, note.clone().unbind()));
        drop(before);
        Ok(note)
    }
}

pub fn notes(notes: Vec<aw::Note>) -> Vec<Note> {
    notes.into_iter().map(Note).collect()
}

/// A note that Python gave, which may be plain text.
pub fn given_note(note: &Bound<'_, PyAny>) -> PyResult<aw::Note> {
    let code = match note.getattr_opt("code")? {
        Some(code) => aw::NoteCode::new(&text_of(&code)?),
        None => None,
    };
    Ok(aw::Note::new(code.unwrap_or(aw::NoteCode::Other), text_of(note)?))
}

pub fn setting(message: String) -> PyErr {
    PyValueError::new_err(message)
}

/// The core's error as the exception that Python has for it.
pub fn raise(error: aw::Error) -> PyErr {
    let message = wording(error.to_string());
    let code = error.code();
    let (name, readings) = match error {
        aw::Error::NotAnAmount(_) => ("NotAnAmount", None),
        aw::Error::Ambiguous { readings, .. } => ("AmbiguousAmount", Some(readings)),
        aw::Error::CurrencyMismatch(_) => ("CurrencyMismatch", None),
        aw::Error::BasisMismatch(_) => ("BasisMismatch", None),
        aw::Error::KindMismatch(_) => ("TypeMismatch", None),
        aw::Error::RangeNotSupported(_) => ("RangeNotSupported", None),
        aw::Error::TooFarApart => ("AmountError", None),
        _ => return setting(message),
    };
    Python::attach(|py| {
        let error = own_error(py, name, message, readings).unwrap_or_else(|e| e);
        // The other classes have a code of their own.
        if name == "AmountError" {
            if let Err(e) = error.value(py).setattr("code", code) {
                return e;
            }
        }
        error
    })
}

pub fn own_error(
    py: Python<'_>,
    name: &str,
    message: String,
    readings: Option<Vec<String>>,
) -> PyResult<PyErr> {
    let class = py.import("amount_wrangler._types")?.getattr(name)?;
    let error = match readings {
        Some(readings) => class.call1((message, PyTuple::new(py, readings)?))?,
        None => class.call1((message,))?,
    };
    Ok(PyErr::from_value(error))
}

/// Whether what only one of two amounts states is an error now: see `strict_mode`.
pub fn is_strict(py: Python<'_>) -> PyResult<aw::Unstated> {
    let on = strict_variable(py)?.call_method0("get")?.is_truthy()?;
    Ok(if on { aw::Unstated::Refuse } else { aw::Unstated::Assume })
}

/// Warn at the line `level` calls up, so that it is one of the program's own.
pub fn warn(py: Python<'_>, note: String, level: i32) -> PyResult<()> {
    let note = CString::new(wording(note)).unwrap_or_default();
    PyErr::warn(py, warning_class(py)?, &note, level)
}

/// Exactly the number that `value` is, which has to be a Decimal or an int.
pub fn decimal(value: &Bound<'_, PyAny>, name: &str) -> PyResult<aw::Decimal> {
    let py = value.py();
    let is_number = value.is_instance_of::<PyInt>() || value.is_instance(decimal_class(py)?)?;
    if !is_number || value.is_instance_of::<PyBool>() {
        let hint = if value.is_instance_of::<PyFloat>() {
            ": a float has already lost the exact value"
        } else {
            ""
        };
        let class: String = value.get_type().name()?.extract()?;
        return Err(PyTypeError::new_err(format!(
            "{name} must be a Decimal or an int, not {class}{hint}"
        )));
    }
    let text: String = value.str()?.extract()?;
    let (digits, places) = text.split_once(['E', 'e']).unwrap_or((&text, "0"));
    match (digits.parse::<aw::Decimal>(), places.parse::<i64>()) {
        (Ok(digits), Ok(places)) if places.abs() + (digits.exponent().abs() as i64) < 1_000_000 => {
            Ok(digits.moved(places as i32))
        }
        (Ok(_), _) => Err(setting(format!("{name} is too large or too small: {text}"))),
        _ => Err(setting(format!("{name} must be a finite number, got {text}"))),
    }
}

pub fn to_python<'py>(py: Python<'py>, value: &aw::Decimal) -> PyResult<Bound<'py, PyAny>> {
    let text = if value.exponent() > 0 {
        // Not written out: 1E+999999 has a million digits.
        let (digits, places) = value.digits_and_exponent();
        format!("{digits}E+{places}")
    } else {
        value.to_string()
    };
    decimal_class(py)?.call1((text,))
}

/// The value of a `Kind` or a `Basis`, given as one or as its text.
pub fn value_of(class: &Bound<'_, PyAny>, given: &Bound<'_, PyAny>) -> PyResult<String> {
    class.call1((given,))?.getattr("value")?.extract()
}

pub fn basis(given: &Bound<'_, PyAny>) -> PyResult<aw::Basis> {
    if let Ok(text) = given.cast::<PyString>().map(|t| t.to_str().unwrap_or("").to_string()) {
        // `Basis` is text in Python, so this is it too.
        match text.as_str() {
            "gross" => return Ok(aw::Basis::Gross),
            "net" => return Ok(aw::Basis::Net),
            "unspecified" => return Ok(aw::Basis::Unspecified),
            _ => {}
        }
    }
    // Python says what is wrong with it.
    value_of(basis_class(given.py())?, given)?;
    Err(setting("unknown basis".into()))
}

pub fn currency(code: &Bound<'_, PyAny>) -> PyResult<aw::Currency> {
    if let Ok(code) = code.cast::<PyString>() {
        return aw::Currency::new(&code.to_string_lossy()).map_err(raise);
    }
    let code = code.repr()?;
    let hint = "use an ISO 4217 code such as \"EUR\"";
    Err(setting(format!("unknown currency code {code}: {hint}")))
}

pub fn currencies(codes: &Bound<'_, PyAny>) -> PyResult<Vec<aw::Currency>> {
    codes.try_iter()?.map(|code| currency(&code?)).collect()
}
