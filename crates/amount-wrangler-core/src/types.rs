//! The value types, and the rules for what may be combined with what.

use std::collections::HashSet;
use std::fmt;

use crate::decimal::Decimal;
use crate::error::Error;
use crate::format::Format;
use crate::note::{Note, NoteCode};
use crate::text::quoted;
use crate::vocab::{exponent_of, Currency};

/// An amount and a percentage never mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Amount,
    Percent,
}

/// Declared by the caller or written in the text; never inferred from a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Basis {
    Gross,
    Net,
    #[default]
    Unspecified,
}

impl Basis {
    pub fn as_str(self) -> &'static str {
        match self {
            Basis::Gross => "gross",
            Basis::Net => "net",
            Basis::Unspecified => "unspecified",
        }
    }
}

/// One amount, one percentage, or a range of either.
///
/// `low` and `high` are equal unless a range was written. `==` compares what the amount means, so
/// `5.2 Cr` equals `52 million`; how it was written (`quantum`, `text`) and how sure the reading
/// is (`confidence`, `notes`) do not count.
#[derive(Debug, Clone)]
pub struct Amount {
    pub low: Decimal,
    pub high: Decimal,
    pub kind: Kind,
    /// None when it was not written or is shared by several countries.
    pub currency: Option<Currency>,
    /// What a shared mark could be: `$` gives USD, SGD, AUD and others.
    pub currency_options: Vec<Currency>,
    pub basis: Basis,
    pub approximate: bool,
    /// Size of the last digit written: 1000000 for "5.0 Cr", 10000000 for "5 Cr".
    pub quantum: Option<Decimal>,
    /// 1.0 when everything was written, 0.8 when something was assumed, 0.5 when part is open.
    pub confidence: f64,
    /// What was assumed or left open, in words.
    pub notes: Vec<Note>,
    pub text: String,
}

impl PartialEq for Amount {
    fn eq(&self, other: &Amount) -> bool {
        self.low == other.low
            && self.high == other.high
            && self.kind == other.kind
            && self.currency == other.currency
            && self.currency_options == other.currency_options
            && self.basis == other.basis
            && self.approximate == other.approximate
    }
}

impl Eq for Amount {}

impl std::hash::Hash for Amount {
    /// Of what `==` compares.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (&self.low, &self.high, self.kind, self.currency, &self.currency_options).hash(state);
        (self.basis, self.approximate).hash(state);
    }
}

impl fmt::Display for Amount {
    /// Text that reads as the same amount, as `Format::new().write(amount)` gives it. With
    /// `{:.2}` it has two decimals at most, as with `Format::new().digits(2)`.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Some(digits) = f.precision() else {
            return f.pad(&Format::new().write(self).unwrap_or_default());
        };
        let digits = u32::try_from(digits).unwrap_or(u32::MAX);
        let text = Format::new().digits(digits).write(self).unwrap_or_default();
        // The formatter would cut the text at its precision.
        match (f.align(), f.width().unwrap_or(0)) {
            (Some(fmt::Alignment::Right), width) => write!(f, "{text:>width$}"),
            (Some(fmt::Alignment::Center), width) => write!(f, "{text:^width$}"),
            (_, width) => write!(f, "{text:<width$}"),
        }
    }
}

/// How to treat what only one of two amounts states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unstated {
    /// It is taken to hold for the other, with a note.
    #[default]
    Assume,
    /// It is an error.
    Refuse,
}

impl Amount {
    /// An amount from a number you already have.
    pub fn of(value: impl Into<Decimal>, currency: Option<Currency>) -> Amount {
        let value = value.into();
        Amount {
            low: value.clone(),
            high: value,
            kind: Kind::Amount,
            currency,
            currency_options: Vec::new(),
            basis: Basis::Unspecified,
            approximate: false,
            quantum: None,
            confidence: 1.0,
            notes: Vec::new(),
            text: String::new(),
        }
    }

    /// The same amount, stated to be gross or net.
    pub fn with_basis(self, basis: Basis) -> Amount {
        Amount { basis, ..self }
    }

    pub(crate) fn percent(low: Decimal, high: Decimal, quantum: Decimal) -> Amount {
        let quantum = Some(quantum);
        Amount { high, kind: Kind::Percent, quantum, ..Amount::of(low, None) }
    }

    pub fn is_range(&self) -> bool {
        self.low != self.high
    }

    /// The number. A range has two, so that is an error: use `low` and `high`.
    pub fn value(&self) -> Result<&Decimal, Error> {
        if self.is_range() {
            return Err(Error::RangeNotSupported(format!(
                "{} is a range with no single value; use .low and .high",
                self.short()
            )));
        }
        Ok(&self.low)
    }

    /// The value counted in `scale`: `€1.2bn` to `"million"` is `1200`.
    pub fn to(&self, scale: &str) -> Result<Decimal, Error> {
        if self.kind == Kind::Percent {
            return match scale.trim().to_lowercase().as_str() {
                "%" | "percent" => Ok(self.value()?.clone()),
                "bps" | "bp" | "basis points" => Ok(self.value()?.shift(2)),
                _ => Err(Error::KindMismatch(format!(
                    "a percentage cannot be counted in {}",
                    quoted(scale)
                ))),
            };
        }
        let places = exponent_of(scale).ok_or_else(|| {
            Error::Setting(format!(
                "unknown scale {}: use thousand, million, billion, crore, ...",
                quoted(scale)
            ))
        })?;
        Ok(self.value()?.shift(-places))
    }

    /// What the currency can be; empty if nothing states one.
    pub fn currencies(&self) -> &[Currency] {
        self.currency.as_ref().map_or(&self.currency_options, std::slice::from_ref)
    }

    /// The sum, if both mean the same thing.
    pub fn add(&self, other: &Amount, unstated: Unstated) -> Result<Amount, Error> {
        self.combine(&other.low, other, "add", unstated)
    }

    /// The difference, if both mean the same thing.
    pub fn subtract(&self, other: &Amount, unstated: Unstated) -> Result<Amount, Error> {
        self.combine(&other.low.negated(), other, "subtract", unstated)
    }

    /// Which is larger, if both mean the same thing.
    pub fn compare(&self, other: &Amount, unstated: Unstated) -> Result<std::cmp::Ordering, Error> {
        self.common(other, "compare", unstated)?;
        Ok(self.low.cmp(&other.low))
    }

    /// What adding or comparing the two takes for granted: "one amount has no currency; it was
    /// taken as USD". Empty if both state the same.
    pub fn assumed(&self, other: &Amount) -> Result<Vec<Note>, Error> {
        Ok(self.common(other, "compare", Unstated::Assume)?.2)
    }

    /// The amount with the other sign.
    pub fn negated(&self) -> Result<Amount, Error> {
        let value = self.value()?.negated();
        Ok(Amount { low: value.clone(), high: value, ..self.clone() })
    }

    fn short(&self) -> String {
        if self.text.is_empty() {
            self.to_string()
        } else {
            quoted(&self.text)
        }
    }

    /// The sum of this and `more`, which is `other` or the same with the other sign.
    fn combine(
        &self,
        more: &Decimal,
        other: &Amount,
        verb: &str,
        unstated: Unstated,
    ) -> Result<Amount, Error> {
        let (shared, basis, assumed) = self.common(other, verb, unstated)?;
        let value = self.low.checked_add(more).ok_or(Error::TooFarApart)?;
        let least = self.confidence.min(other.confidence);
        let confidence = if assumed.is_empty() { least } else { least.min(0.8) };
        let mut notes = self.notes.clone();
        for note in other.notes.iter().chain(&assumed) {
            if !notes.contains(note) {
                notes.push(note.clone());
            }
        }
        let (currency, currency_options) = one_or_open(shared);
        Ok(Amount {
            low: value.clone(),
            high: value,
            kind: self.kind,
            currency,
            currency_options,
            basis,
            approximate: self.approximate || other.approximate,
            // A sum is only as fine as its coarsest part.
            quantum: self.quantum.clone().max(other.quantum.clone()),
            confidence,
            notes,
            text: String::new(),
        })
    }

    /// What both amounts agree on, or the mismatch.
    fn common(
        &self,
        other: &Amount,
        verb: &str,
        unstated: Unstated,
    ) -> Result<(Vec<Currency>, Basis, Vec<Note>), Error> {
        if self.kind != other.kind {
            return Err(Error::KindMismatch(format!("cannot {verb} a percentage and an amount")));
        }
        if let Some(range) = [self, other].into_iter().find(|a| a.is_range()) {
            let range = range.short();
            return Err(Error::RangeNotSupported(format!("cannot {verb} the range {range}")));
        }
        let mut notes = Vec::new();
        let strict = unstated == Unstated::Refuse;

        let (first, second) = (self.currencies(), other.currencies());
        let shared = narrow(first, second);
        let mut assumed = None;
        if !first.is_empty() && !second.is_empty() {
            if shared.is_empty() {
                let (a, b) = (names(first), names(second));
                return Err(Error::CurrencyMismatch(format!("cannot {verb} {a} and {b} amounts")));
            }
            if !same_set(first, second) {
                assumed = Some(taken_as(first, second, &shared));
            }
        } else if !shared.is_empty() {
            let shared = names(&shared);
            assumed = Some(format!("one amount has no currency; it was taken as {shared}"));
        }
        if let Some(note) = assumed {
            if strict {
                return Err(Error::CurrencyMismatch(format!("strict mode: {note}")));
            }
            notes.push(Note::new(NoteCode::CurrencyAssumed, note));
        }

        let basis = match (self.basis, other.basis) {
            (a, b) if a == b => a,
            (Basis::Unspecified, b) | (b, Basis::Unspecified) => {
                let note =
                    format!("one amount does not say gross or net; it was taken as {}", b.as_str());
                if strict {
                    return Err(Error::BasisMismatch(format!("strict mode: {note}")));
                }
                notes.push(Note::new(NoteCode::BasisAssumed, note));
                b
            }
            (a, b) => {
                let (a, b) = (a.as_str(), b.as_str());
                return Err(Error::BasisMismatch(format!("cannot {verb} {a} and {b} amounts")));
            }
        };
        Ok((shared, basis, notes))
    }
}

/// The sum, refusing amounts that do not mean the same thing. An empty total has no currency or
/// basis, so it is an error.
///
/// ```
/// use amount_wrangler::{parse_amount, total, Unstated};
/// let amounts = [parse_amount("US$1.5M").unwrap(), parse_amount("US$250k").unwrap()];
/// assert_eq!(total(&amounts, Unstated::Assume).unwrap().to_string(), "US$1.75 million");
/// let mixed = [parse_amount("US$1.5M").unwrap(), parse_amount("€250k").unwrap()];
/// assert!(total(&mixed, Unstated::Assume).is_err());
/// ```
pub fn total(amounts: &[Amount], unstated: Unstated) -> Result<Amount, Error> {
    let (first, rest) = amounts.split_first().ok_or_else(|| {
        Error::Setting("nothing to add up: an empty total has no currency or basis".into())
    })?;
    let mut sum = first.clone();
    // Kept aside: each step would copy and search them all.
    let mut notes = std::mem::take(&mut sum.notes);
    let mut known: HashSet<Note> = notes.iter().cloned().collect();
    for amount in rest {
        sum = sum.add(amount, unstated)?;
        notes.extend(sum.notes.drain(..).filter(|note| known.insert(note.clone())));
    }
    Ok(Amount { notes, ..sum })
}

/// What two currencies can both be. Empty if they are different, or if neither is stated.
pub(crate) fn narrow(a: &[Currency], b: &[Currency]) -> Vec<Currency> {
    if a.is_empty() || b.is_empty() {
        return if a.is_empty() { b.to_vec() } else { a.to_vec() };
    }
    a.iter().copied().filter(|c| b.contains(c)).collect()
}

pub(crate) fn same_set(a: &[Currency], b: &[Currency]) -> bool {
    a.iter().all(|c| b.contains(c)) && b.iter().all(|c| a.contains(c))
}

pub(crate) fn one_or_open(shared: Vec<Currency>) -> (Option<Currency>, Vec<Currency>) {
    if shared.len() == 1 {
        (Some(shared[0]), Vec::new())
    } else {
        (None, shared)
    }
}

/// The note on a currency that is open on one side only.
pub(crate) fn taken_as(first: &[Currency], second: &[Currency], shared: &[Currency]) -> String {
    let open = if second.len() > first.len() { second } else { first };
    format!("{} was taken as {}", names(open), names(shared))
}

pub(crate) fn names(codes: &[Currency]) -> String {
    match codes {
        [one] => one.to_string(),
        _ => {
            let more = if codes.len() > 3 { ", ..." } else { "" };
            format!("an open currency ({}{more})", joined(&codes[..codes.len().min(3)], ", "))
        }
    }
}

pub(crate) fn joined(codes: &[Currency], between: &str) -> String {
    codes.iter().map(Currency::as_str).collect::<Vec<_>>().join(between)
}

/// What a table header says about the numbers under it: `(US$ in millions)`.
#[derive(Debug, Clone, Default)]
pub struct Scale {
    /// The power of ten: 6 for million.
    pub places: u32,
    pub currency: Option<Currency>,
    pub currency_options: Vec<Currency>,
    /// What the header leaves out, as written: `["per share data"]`.
    pub exceptions: Vec<String>,
    pub text: String,
}

impl PartialEq for Scale {
    /// Two headers are equal if they say the same, in whatever words.
    fn eq(&self, other: &Scale) -> bool {
        self.places == other.places
            && self.currency == other.currency
            && self.currency_options == other.currency_options
            && self.exceptions == other.exceptions
    }
}

impl Eq for Scale {}

impl std::hash::Hash for Scale {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.places, self.currency, &self.currency_options, &self.exceptions).hash(state);
    }
}

impl Scale {
    /// A scale of ten to the `places`, for a unit that you know: 6 for million. Reading an amount
    /// with more than a thousand places is an error.
    pub fn new(places: u32, currency: Option<Currency>) -> Scale {
        Scale { places, currency, ..Scale::default() }
    }

    /// What the currency can be; empty if nothing states one.
    pub fn currencies(&self) -> &[Currency] {
        self.currency.as_ref().map_or(&self.currency_options, std::slice::from_ref)
    }
}
