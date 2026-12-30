#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod agree;
mod check;
/// What the command does. It is here for the program itself and for the Python package.
#[cfg(feature = "cli")]
#[doc(hidden)]
pub mod cli;
mod column;
mod decimal;
mod error;
mod find;
mod format;
mod header;
mod languages;
mod note;
mod numbers;
mod parse;
mod pattern;
#[rustfmt::skip]
mod patterns;
mod rows;
mod text;
#[cfg(feature = "tool")]
pub mod tool;
mod types;
mod vocab;

pub use agree::{agrees, find_agreeing, Agreement, How, Tolerance};
pub use check::{check_text, Checked, Support};
pub use column::{one_meaning, Cell, ColumnReading, Issue, IssueKind};
pub use decimal::{Decimal, NotADecimal};
pub use error::Error;
pub use find::{find_amounts, Found};
pub use format::{choose_unit, choose_unit_for, format_header, Fit, Format, Style, Unit};
pub use header::detect_scale;
pub use note::{Note, NoteCode};
pub use numbers::DecimalMark;
pub use parse::{diagnose, parse_amount, Cr, Diagnostic, Reader, Status};
pub use types::{total, Amount, Basis, Kind, Scale, Unstated};
pub use vocab::{exponent_of, Currency};
