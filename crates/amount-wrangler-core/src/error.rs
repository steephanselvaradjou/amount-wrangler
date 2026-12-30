//! Why a text gave no amount, or why two amounts may not be combined.

use std::fmt;

use crate::text::quoted;

/// Every error of this library.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The text is not one amount.
    NotAnAmount(String),
    /// The text has more than one sensible reading. `readings` says what they are, where they
    /// can be told.
    Ambiguous { reason: String, readings: Vec<String> },
    /// The currencies differ, or an amount contradicts its header.
    CurrencyMismatch(String),
    /// One is gross and the other net.
    BasisMismatch(String),
    /// One is a percentage and the other an amount.
    KindMismatch(String),
    /// A range has no single value, so it cannot be added or compared.
    RangeNotSupported(String),
    /// The amounts are so far apart in size that their exact sum would have thousands of digits.
    TooFarApart,
    /// A setting is wrong, such as an unknown currency code.
    Setting(String),
}

impl Error {
    /// What kind of error it is, for programs. The codes stay as they are, while the words may
    /// change.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotAnAmount(_) => "not_an_amount",
            Error::Ambiguous { .. } => "ambiguous",
            Error::CurrencyMismatch(_) => "currency_mismatch",
            Error::BasisMismatch(_) => "basis_mismatch",
            Error::KindMismatch(_) => "kind_mismatch",
            Error::RangeNotSupported(_) => "range_not_supported",
            Error::TooFarApart => "too_far_apart",
            Error::Setting(_) => "setting",
        }
    }

    pub(crate) fn ambiguous(reason: impl Into<String>) -> Error {
        Error::Ambiguous { reason: reason.into(), readings: Vec::new() }
    }

    pub(crate) fn readings(reason: impl Into<String>, readings: Vec<String>) -> Error {
        Error::Ambiguous { reason: reason.into(), readings }
    }

    /// An engine gave up, so what was found may be wrong: see `pattern::certain`.
    pub(crate) fn too_involved(text: &str) -> Error {
        Error::ambiguous(format!("{} is too involved to be read with certainty", quoted(text)))
    }

    pub(crate) fn not(reason: impl Into<String>) -> Error {
        Error::NotAnAmount(reason.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Error::Ambiguous { reason, .. } => reason,
            Error::NotAnAmount(reason)
            | Error::CurrencyMismatch(reason)
            | Error::BasisMismatch(reason)
            | Error::KindMismatch(reason)
            | Error::RangeNotSupported(reason)
            | Error::Setting(reason) => reason,
            Error::TooFarApart => "these amounts are too far apart in size to add exactly",
        })
    }
}

impl std::error::Error for Error {}
