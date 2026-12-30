//! The settings of a call, and the readers made from them.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use amount_wrangler as aw;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyString, PyTuple};

use crate::amount::{Amount, Scale};
use crate::convert::{basis, currency, notes, setting, text_of, wording, Note};

/// The status, the amount, the reason, the readings and the notes.
#[derive(IntoPyObject)]
pub struct Reading(&'static str, Option<Amount>, String, Vec<String>, Vec<Note>);

impl From<aw::Diagnostic> for Reading {
    fn from(d: aw::Diagnostic) -> Reading {
        let amount = d.amount.map(Amount::from);
        Reading(d.status.as_str(), amount, wording(d.reason), d.readings, notes(d.notes))
    }
}

#[derive(Clone, PartialEq, Hash, Default)]
enum Header {
    #[default]
    None,
    Text(String),
    Known(aw::Scale),
}

/// What a call says beside its text. A column says the same for each of its cells.
#[derive(Clone, PartialEq, Hash, Default)]
pub struct Key {
    header: Header,
    label: Option<String>,
    basis: Option<aw::Basis>,
    currency: Option<aw::Currency>,
    mark: Option<aw::DecimalMark>,
    cr: Option<aw::Cr>,
}

/// `(scale, label, basis, default_currency, decimal_mark, cr)`, each None if it is not given.
pub enum Settings {
    None,
    /// A scale and nothing else, which keeps its reader itself.
    Scale(Arc<aw::Reader>),
    Some(Key),
}

impl<'py> FromPyObject<'_, 'py> for Settings {
    type Error = PyErr;

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Settings> {
        if object.is_none() {
            return Ok(Settings::None);
        }
        let given = object.cast::<PyTuple>()?;
        let get = |i: usize| -> PyResult<Option<Bound<'py, PyAny>>> {
            Ok(Some(given.get_item(i)?).filter(|v| !v.is_none()))
        };
        let scale = get(0)?;
        if let Some(Ok(scale)) = scale.as_ref().map(|s| s.cast::<Scale>()) {
            if given.iter().skip(1).all(|v| v.is_none()) {
                return Ok(Settings::Scale(scale.get().reader()));
            }
        }
        let header = match scale {
            None => Header::None,
            Some(scale) if scale.is_instance_of::<PyString>() => Header::Text(text_of(&scale)?),
            Some(scale) => match scale.cast::<Scale>() {
                Ok(scale) => Header::Known(scale.get().inner.clone()),
                Err(_) => {
                    let class = scale.get_type().name()?;
                    let message = format!("scale is a header or a Scale, not {class}");
                    return Err(PyTypeError::new_err(message));
                }
            },
        };
        let one_of = |i: usize, name: &str, first: &str, second: &str| {
            let Some(value) = get(i)? else { return Ok(None) };
            let text: Option<String> = value.extract().ok();
            match text {
                Some(text) if text == first => Ok(Some(true)),
                Some(text) if text == second => Ok(Some(false)),
                _ => Err(setting(format!(
                    "{name} must be \"{first}\" or \"{second}\", got {}",
                    value.repr()?
                ))),
            }
        };
        let (dot, comma) = (aw::DecimalMark::Dot, aw::DecimalMark::Comma);
        let mark =
            one_of(4, "decimal_mark", ".", ",")?.map(|is_dot| if is_dot { dot } else { comma });
        let cr = one_of(5, "cr", "crore", "credit")?.map(|crore| {
            if crore {
                aw::Cr::Crore
            } else {
                aw::Cr::Credit
            }
        });
        let currency = get(3)?.map(|c| currency(&c)).transpose()?;
        let basis = get(2)?.map(|b| basis(&b)).transpose()?;
        let label = get(1)?.map(|label| text_of(&label)).transpose()?;
        Ok(Settings::Some(Key { header, label, basis, currency, mark, cr }))
    }
}

/// By the hash of the key, since a key is only borrowed until it is known to be new.
type Kept = HashMap<u64, Vec<(Key, Arc<aw::Reader>)>>;

/// A reader works its header and label out once, so those in use are kept.
const MOST: usize = 4096;
/// Longer than any header or label that is read, in bytes. What is refused is not kept.
const LONGEST: usize = 8_000;

impl Settings {
    pub fn reader(self) -> PyResult<Arc<aw::Reader>> {
        static PLAIN: OnceLock<Arc<aw::Reader>> = OnceLock::new();
        let key = match self {
            Settings::None => return Ok(PLAIN.get_or_init(Default::default).clone()),
            Settings::Scale(reader) => return Ok(reader),
            Settings::Some(key) => key,
        };
        static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
        let kept = KEPT.get_or_init(Default::default);
        Ok(key.reader(&mut kept.lock().unwrap_or_else(PoisonError::into_inner)))
    }
}

impl Key {
    /// Two scales are equal whatever their text, which says if they have decimal commas.
    fn is_same(&self, other: &Key) -> bool {
        let text = |key: &Key| match &key.header {
            Header::Known(scale) => scale.text.clone(),
            _ => String::new(),
        };
        self == other && text(self) == text(other)
    }

    fn reader(mut self, kept: &mut Kept) -> Arc<aw::Reader> {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        let hash = hasher.finish();
        let known = kept.get(&hash).and_then(|all| all.iter().find(|(k, _)| k.is_same(&self)));
        if let Some((_, reader)) = known {
            return reader.clone();
        }
        // A column has one header and many rows, so the header is worked out once for all.
        let reader = match self.label.take() {
            Some(label) => {
                let column = self.clone().reader(kept);
                self.label = Some(label);
                column.row(self.label.as_deref().unwrap_or(""))
            }
            None => self.make(),
        };
        let reader = Arc::new(reader);
        let header = match &self.header {
            Header::Text(text) => text.len(),
            Header::Known(scale) => scale.text.len(),
            Header::None => 0,
        };
        if header.max(self.label.as_ref().map_or(0, String::len)) > LONGEST {
            return reader;
        }
        if kept.len() >= MOST {
            kept.clear();
        }
        kept.entry(hash).or_default().push((self, reader.clone()));
        reader
    }

    fn make(&self) -> aw::Reader {
        let mut reader = aw::Reader::new();
        reader = match &self.header {
            Header::None => reader,
            Header::Text(text) => reader.header(text),
            Header::Known(scale) => reader.scale(scale.clone()),
        };
        if let Some(basis) = self.basis {
            reader = reader.basis(basis);
        }
        if let Some(currency) = self.currency {
            reader = reader.default_currency(currency);
        }
        if let Some(mark) = self.mark {
            reader = reader.decimal_mark(mark);
        }
        if let Some(cr) = self.cr {
            reader = reader.cr(cr);
        }
        reader
    }
}
