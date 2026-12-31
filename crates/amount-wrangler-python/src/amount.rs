//! The classes `Amount` and `Scale`.

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use amount_wrangler as aw;
use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyTuple, PyType};

use crate::convert::{
    self, basis, basis_class, currencies, currency, decimal, given_note, is_strict, kind_class,
    own_error, raise, setting, text_of, to_python, value_of, warn,
};

/// One amount, one percentage, or a range of either.
///
/// ``low`` and ``high`` are equal unless a range was written. ``==`` compares what the amount
/// means, so ``5.2 Cr`` equals ``52 million``; how it was written (``quantum``, ``text``) and how
/// sure the reading is (``confidence``, ``notes``) do not count.
#[pyclass(frozen, module = "amount_wrangler")]
#[derive(Clone)]
pub struct Amount {
    pub inner: aw::Amount,
}

impl From<aw::Amount> for Amount {
    fn from(inner: aw::Amount) -> Amount {
        Amount { inner }
    }
}

fn codes<'py>(py: Python<'py>, codes: &[aw::Currency]) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(py, codes.iter().map(|c| c.as_str()))
}

fn give_one(currency: &Option<aw::Currency>, options: &[aw::Currency]) -> PyResult<()> {
    if currency.is_some() && !options.is_empty() {
        return Err(setting("give a currency or its options, not both".into()));
    }
    Ok(())
}

/// `add` with what it takes for granted as warnings, which are errors in strict mode.
pub fn combine(
    py: Python<'_>,
    a: &aw::Amount,
    b: &aw::Amount,
    add: bool,
    level: i32,
) -> PyResult<aw::Amount> {
    let strict = is_strict(py)?;
    let result = if add { a.add(b, strict) } else { a.subtract(b, strict) };
    let result = result.map_err(raise)?;
    for note in a.assumed(b).map_err(raise)? {
        warn(py, note.text, level)?;
    }
    Ok(result)
}

/// `other` as an amount, or why it is none.
fn amount<'a, 'py>(other: &'a Bound<'py, PyAny>, verb: &str) -> PyResult<&'a Bound<'py, Amount>> {
    other.cast::<Amount>().or_else(|_| {
        let class = other.get_type().name()?;
        let message = format!(
            "cannot {verb} a plain {class} and an amount: wrap the number with Amount.of(...) so \
             its currency and basis are stated"
        );
        Err(own_error(other.py(), "TypeMismatch", message, None)?)
    })
}

#[pymethods]
impl Amount {
    #[new]
    #[pyo3(signature = (low, high, kind=None, currency=None, currency_options=None, basis=None,
                        approximate=false, quantum=None, confidence=1.0, notes=None, text=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        low: &Bound<'_, PyAny>,
        high: &Bound<'_, PyAny>,
        kind: Option<&Bound<'_, PyAny>>,
        currency: Option<&Bound<'_, PyAny>>,
        currency_options: Option<&Bound<'_, PyAny>>,
        basis: Option<&Bound<'_, PyAny>>,
        approximate: bool,
        quantum: Option<&Bound<'_, PyAny>>,
        confidence: f64,
        notes: Option<Vec<Bound<'_, PyAny>>>,
        text: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Amount> {
        let py = low.py();
        let (low, high) = (decimal(low, "low")?, decimal(high, "high")?);
        let kind = match kind {
            Some(kind) if value_of(kind_class(py)?, kind)? == "percent" => aw::Kind::Percent,
            _ => aw::Kind::Amount,
        };
        let basis = basis.map(self::basis).transpose()?.unwrap_or_default();
        if low > high {
            return Err(setting(format!("low {low} is above high {high}")));
        }
        let currency = currency.map(self::currency).transpose()?;
        let options = currency_options.map(currencies).transpose()?.unwrap_or_default();
        give_one(&currency, &options)?;
        if kind == aw::Kind::Percent && (currency.is_some() || !options.is_empty()) {
            return Err(setting("a percentage has no currency".into()));
        }
        let inner = aw::Amount {
            high,
            kind,
            currency_options: options,
            basis,
            approximate,
            quantum: quantum.map(|q| decimal(q, "quantum")).transpose()?,
            confidence,
            notes: notes.unwrap_or_default().iter().map(given_note).collect::<PyResult<_>>()?,
            text: text.map(text_of).transpose()?.unwrap_or_default(),
            ..aw::Amount::of(low, currency)
        };
        Ok(Amount { inner })
    }

    /// An amount from a number you already have.
    #[classmethod]
    #[pyo3(signature = (value, currency=None, basis=None, kind=None))]
    fn of(
        _class: &Bound<'_, PyType>,
        value: &Bound<'_, PyAny>,
        currency: Option<&Bound<'_, PyAny>>,
        basis: Option<&Bound<'_, PyAny>>,
        kind: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Amount> {
        decimal(value, "value")?;
        Amount::new(value, value, kind, currency, None, basis, false, None, 1.0, None, None)
    }

    #[getter]
    fn low<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, &self.inner.low)
    }

    #[getter]
    fn high<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, &self.inner.high)
    }

    #[getter]
    fn kind<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let is_percent = self.inner.kind == aw::Kind::Percent;
        kind_class(py)?.getattr(if is_percent { "PERCENT" } else { "AMOUNT" })
    }

    /// ISO code, or None when it was not written or is shared by several countries.
    #[getter]
    fn currency(&self) -> Option<&str> {
        self.inner.currency.as_ref().map(|c| c.as_str())
    }

    /// What a shared mark could be: ``$`` gives USD, SGD, AUD and others.
    #[getter]
    fn currency_options<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        codes(py, &self.inner.currency_options)
    }

    #[getter]
    fn basis<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        basis_class(py)?.getattr(match self.inner.basis {
            aw::Basis::Gross => "GROSS",
            aw::Basis::Net => "NET",
            aw::Basis::Unspecified => "UNSPECIFIED",
        })
    }

    #[getter]
    fn approximate(&self) -> bool {
        self.inner.approximate
    }

    /// Size of the last digit written: 1000000 for "5.0 Cr", 10000000 for "5 Cr".
    #[getter]
    fn quantum<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let full = |q: &aw::Decimal| if q.exponent() < 100 { q.shift(0) } else { q.clone() };
        self.inner.quantum.as_ref().map(|q| to_python(py, &full(q))).transpose()
    }

    /// 1.0 when everything was written, 0.8 when something was assumed, 0.5 when part is open.
    #[getter]
    fn confidence(&self) -> f64 {
        self.inner.confidence
    }

    /// What was assumed or left open, in words. Each is a :class:`Note`, text with a ``code``.
    #[getter]
    fn notes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, convert::notes(self.inner.notes.clone()))
    }

    #[getter]
    fn text(&self) -> &str {
        &self.inner.text
    }

    #[getter]
    fn is_range(&self) -> bool {
        self.inner.is_range()
    }

    /// The number. A range has two, so it raises: use ``low`` and ``high``.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, self.inner.value().map_err(raise)?)
    }

    /// The value counted in ``scale``: ``€1.2bn`` to ``"million"`` is ``Decimal('1200')``.
    fn to<'py>(&self, py: Python<'py>, scale: &str) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, &self.inner.to(scale).map_err(raise)?)
    }

    fn __add__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Amount> {
        Ok(combine(py, &self.inner, &amount(other, "add")?.get().inner, true, 1)?.into())
    }

    fn __radd__(slf: PyRef<'_, Self>, other: &Bound<'_, PyAny>) -> PyResult<Py<Amount>> {
        // sum() starts from the int 0.
        if other.is_exact_instance_of::<PyInt>() && !other.is_truthy()? {
            return Ok(slf.into());
        }
        let sum = combine(slf.py(), &amount(other, "add")?.get().inner, &slf.inner, true, 1)?;
        Py::new(slf.py(), Amount::from(sum))
    }

    fn __sub__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Amount> {
        Ok(combine(py, &self.inner, &amount(other, "subtract")?.get().inner, false, 1)?.into())
    }

    fn __neg__(&self) -> PyResult<Amount> {
        Ok(self.inner.negated().map_err(raise)?.into())
    }

    fn __abs__(slf: PyRef<'_, Self>) -> PyResult<Py<Amount>> {
        if !slf.inner.value().map_err(raise)?.is_negative() {
            return Ok(slf.into());
        }
        let positive = slf.__neg__()?;
        Py::new(slf.py(), positive)
    }

    fn __richcmp__<'py>(
        &self,
        py: Python<'py>,
        other: &Bound<'py, PyAny>,
        op: CompareOp,
    ) -> PyResult<Py<PyAny>> {
        if matches!(op, CompareOp::Eq | CompareOp::Ne) {
            let Ok(other) = other.cast::<Amount>() else { return Ok(py.NotImplemented()) };
            let same = self.inner == other.get().inner;
            let answer = same == matches!(op, CompareOp::Eq);
            return Ok(answer.into_pyobject(py)?.to_owned().into_any().unbind());
        }
        let other = &amount(other, "compare")?.get().inner;
        let order: Ordering = self.inner.compare(other, is_strict(py)?).map_err(raise)?;
        for note in self.inner.assumed(other).map_err(raise)? {
            warn(py, note.text, 1)?;
        }
        Ok(op.matches(order).into_pyobject(py)?.to_owned().into_any().unbind())
    }

    fn __hash__(&self) -> u64 {
        let a = &self.inner;
        let mut hasher = DefaultHasher::new();
        (&a.low, &a.high, a.kind, a.currency, &a.currency_options).hash(&mut hasher);
        (a.basis, a.approximate).hash(&mut hasher);
        hasher.finish()
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        repr(slf.as_any())
    }

    fn __reduce__<'py>(
        slf: &Bound<'py, Self>,
    ) -> PyResult<(Bound<'py, PyType>, Bound<'py, PyTuple>)> {
        reduce(slf.as_any())
    }

    #[pyo3(signature = (**changes))]
    fn __replace__<'py>(
        slf: &Bound<'py, Self>,
        changes: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        replace(slf.as_any(), changes)
    }
}

/// The names of the fields, which `python/amount_wrangler/_types.py` puts on both classes.
fn fields<'py>(of: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    of.getattr("__match_args__")?.try_iter()?.collect()
}

/// As a dataclass has it: `Scale(multiplier=1000, ...)`.
fn repr(of: &Bound<'_, PyAny>) -> PyResult<String> {
    let mut parts = Vec::new();
    for name in fields(of)? {
        let name: String = name.extract()?;
        parts.push(format!("{name}={}", of.getattr(&*name)?.repr()?));
    }
    Ok(format!("{}({})", of.get_type().name()?, parts.join(", ")))
}

fn reduce<'py>(of: &Bound<'py, PyAny>) -> PyResult<(Bound<'py, PyType>, Bound<'py, PyTuple>)> {
    let mut values = Vec::new();
    for name in fields(of)? {
        values.push(of.getattr(name.extract::<String>()?)?);
    }
    Ok((of.get_type(), PyTuple::new(of.py(), values)?))
}

fn replace<'py>(
    of: &Bound<'py, PyAny>,
    changes: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    of.py().import("dataclasses")?.call_method("replace", (of,), changes)
}

/// What a table header says about the numbers under it: ``(US$ in millions)``.
#[pyclass(frozen, module = "amount_wrangler")]
#[derive(Clone)]
pub struct Scale {
    pub inner: aw::Scale,
    /// The reader for the cells under it, made for the first of them.
    reader: OnceLock<Arc<aw::Reader>>,
}

impl From<aw::Scale> for Scale {
    fn from(inner: aw::Scale) -> Scale {
        Scale { inner, reader: OnceLock::new() }
    }
}

impl Scale {
    pub fn reader(&self) -> Arc<aw::Reader> {
        let make = || Arc::new(aw::Reader::new().scale(self.inner.clone()));
        self.reader.get_or_init(make).clone()
    }
}

#[pymethods]
impl Scale {
    #[new]
    #[pyo3(signature = (multiplier, currency=None, currency_options=None, exceptions=None, text=None))]
    fn new(
        multiplier: &Bound<'_, PyAny>,
        currency: Option<&Bound<'_, PyAny>>,
        currency_options: Option<&Bound<'_, PyAny>>,
        exceptions: Option<Vec<String>>,
        text: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Scale> {
        let currency = currency.map(self::currency).transpose()?;
        let currency_options = currency_options.map(currencies).transpose()?.unwrap_or_default();
        give_one(&currency, &currency_options)?;
        let digits: String = multiplier.str()?.extract()?;
        let zeros = digits.strip_prefix('1').filter(|rest| rest.bytes().all(|b| b == b'0'));
        let Some(zeros) = zeros.filter(|_| multiplier.is_exact_instance_of::<PyInt>()) else {
            let given = multiplier.repr()?;
            return Err(setting(format!("multiplier must be 1, 10, 100, ..., got {given}")));
        };
        Ok(Scale::from(aw::Scale {
            places: zeros.len() as u32,
            currency,
            currency_options,
            exceptions: exceptions.unwrap_or_default(),
            text: text.map(text_of).transpose()?.unwrap_or_default(),
        }))
    }

    #[getter]
    fn multiplier<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let digits = format!("1{}", "0".repeat(self.inner.places as usize));
        py.get_type::<PyInt>().call1((digits,))
    }

    #[getter]
    fn currency(&self) -> Option<&str> {
        self.inner.currency.as_ref().map(|c| c.as_str())
    }

    #[getter]
    fn currency_options<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        codes(py, &self.inner.currency_options)
    }

    /// What the header leaves out, as written: ``("per share data",)``.
    #[getter]
    fn exceptions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, &self.inner.exceptions)
    }

    #[getter]
    fn text(&self) -> &str {
        &self.inner.text
    }

    /// The power of ten: 6 for million.
    #[getter]
    fn places(&self) -> u32 {
        self.inner.places
    }

    /// Read one cell under this header. ``label`` is the row's name, which decides whether an
    /// exception such as "except per share data" covers it. The other settings are those of
    /// :func:`parse_amount`.
    #[pyo3(signature = (cell, *, label=None, basis=None, default_currency=None, decimal_mark=None, cr=None))]
    #[allow(clippy::too_many_arguments)]
    fn apply<'py>(
        slf: &Bound<'py, Self>,
        cell: &Bound<'py, PyAny>,
        label: Option<Bound<'py, PyAny>>,
        basis: Option<Bound<'py, PyAny>>,
        default_currency: Option<Bound<'py, PyAny>>,
        decimal_mark: Option<Bound<'py, PyAny>>,
        cr: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Amount> {
        let py = slf.py();
        let (text, mark) = if cell.is_instance_of::<pyo3::types::PyString>() {
            (text_of(cell)?, decimal_mark)
        } else {
            // In a number the dot is the decimal point.
            let dot = ".".into_pyobject(py)?.into_any();
            (decimal(cell, "cell")?.shift(0).to_string(), Some(dot))
        };
        let settings = (slf, label, basis, default_currency, mark, cr).into_pyobject(py)?;
        let settings: crate::reader::Settings = settings.extract()?;
        settings.reader()?.read(&text).map(Amount::from).map_err(raise)
    }

    fn __eq__(&self, py: Python<'_>, other: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let Ok(other) = other.cast::<Scale>() else { return Ok(py.NotImplemented()) };
        let same = self.inner == other.get().inner;
        Ok(same.into_pyobject(py)?.to_owned().into_any().unbind())
    }

    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.inner.hash(&mut hasher);
        hasher.finish()
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        repr(slf.as_any())
    }

    fn __reduce__<'py>(
        slf: &Bound<'py, Self>,
    ) -> PyResult<(Bound<'py, PyType>, Bound<'py, PyTuple>)> {
        reduce(slf.as_any())
    }

    #[pyo3(signature = (**changes))]
    fn __replace__<'py>(
        slf: &Bound<'py, Self>,
        changes: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        replace(slf.as_any(), changes)
    }
}
