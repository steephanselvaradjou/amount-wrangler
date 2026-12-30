//! Whether an amount that was written down is the amount it was taken from, perhaps rounded.

use crate::decimal::Decimal;
use crate::note::{Note, NoteCode};
use crate::types::{names, narrow, same_set, taken_as, Amount, Basis, Unstated};

/// Rounding that moves a figure by more than this many percent of it gets a note.
const COARSE: i32 = 5;

/// How two amounts agree, or what differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum How {
    Exact,
    Rounded,
    /// The written amount has digits that its source does not.
    MoreDigits,
    Value,
    Currency,
    Basis,
    Kind,
    Range,
    /// Rounded by more than the largest error allowed.
    TooCoarse,
}

impl How {
    pub fn as_str(self) -> &'static str {
        match self {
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
}

/// The answer of [`agrees`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Agreement {
    pub how: How,
    /// How far the written amount is from the source, as a share of the source: 0.25 is 25% off.
    /// None if they cannot be compared, or if the source is zero and the written amount is not.
    pub error: Option<Decimal>,
    pub notes: Vec<Note>,
}

impl Agreement {
    pub fn agrees(&self) -> bool {
        matches!(self.how, How::Exact | How::Rounded)
    }
}

/// How strict [`agrees`] is.
#[derive(Debug, Clone, Default)]
pub struct Tolerance {
    /// How far off rounding may be, as a share: with 0.05, `$1 billion` does not agree with
    /// `$1.3431 billion`. Without it, rounding by more than 5% gets a note.
    pub max_error: Option<Decimal>,
    /// Whether a currency or a basis may be missing on one side.
    pub unstated: Unstated,
}

/// Whether `written` is `source`, or `source` rounded to the digits that were written.
///
/// It works one way: a written amount with more digits than its source does not agree. Halves
/// round away from zero. Every digit counts as written, so `$2,000` agrees with `$1,999.60` and
/// not with `$1,960`.
///
/// ```
/// use amount_wrangler::{agrees, parse_amount, How, Tolerance};
/// let source = parse_amount("€1,343.1 million").unwrap();
/// let of = |text| agrees(&parse_amount(text).unwrap(), &source, &Tolerance::default()).how;
/// assert_eq!(of("€1.34 billion"), How::Rounded);
/// assert_eq!(of("€1.35 billion"), How::Value);
/// assert_eq!(of("$1.34 billion"), How::Currency);
/// ```
pub fn agrees(written: &Amount, source: &Amount, tolerance: &Tolerance) -> Agreement {
    let differs = |how| Agreement { how, error: None, notes: Vec::new() };
    if written.kind != source.kind {
        return differs(How::Kind);
    }
    if written.is_range() != source.is_range() {
        return differs(How::Range);
    }

    let strict = tolerance.unstated == Unstated::Refuse;
    let mut notes = Vec::new();
    let (first, second) = (written.currencies(), source.currencies());
    let shared = narrow(first, second);
    if !first.is_empty() && !second.is_empty() && shared.is_empty() {
        return differs(How::Currency);
    }
    if !same_set(first, second) {
        if strict {
            return differs(How::Currency);
        }
        notes.push(Note::new(
            NoteCode::CurrencyAssumed,
            if !first.is_empty() && !second.is_empty() {
                taken_as(first, second, &shared)
            } else {
                let missing = if second.is_empty() { "source" } else { "written amount" };
                format!("the {missing} has no currency; it was taken as {}", names(&shared))
            },
        ));
    }
    if written.basis != source.basis {
        if strict || ![written.basis, source.basis].contains(&Basis::Unspecified) {
            return differs(How::Basis);
        }
        notes.push(Note::new(NoteCode::BasisAssumed, "only one of the two says gross or net"));
    }

    let (mut how, mut error) = end(&written.low, &source.low, written, source);
    if written.is_range() {
        let (other, further) = end(&written.high, &source.high, written, source);
        let order = [How::Value, How::MoreDigits, How::Rounded, How::Exact];
        let place = |how| order.iter().position(|h| *h == how);
        if place(other) < place(how) {
            how = other;
        }
        error = error.zip(further).map(|(a, b)| a.max(b));
    }
    if let (How::Rounded, Some(off)) = (how, &error) {
        match &tolerance.max_error {
            Some(limit) if off > limit => how = How::TooCoarse,
            None if off.shift(2) > Decimal::from(COARSE) => {
                notes.push(Note::new(
                    NoteCode::Rounding,
                    format!("rounding moved it by {}%", whole(&off.shift(2))),
                ));
            }
            _ => {}
        }
    }
    Agreement { how, error, notes }
}

/// The place in `sources` of each one that `written` agrees with, and how it does.
pub fn find_agreeing<'a>(
    written: &Amount,
    sources: impl IntoIterator<Item = &'a Amount>,
    tolerance: &Tolerance,
) -> Vec<(usize, Agreement)> {
    sources
        .into_iter()
        .map(|source| agrees(written, source, tolerance))
        .enumerate()
        .filter(|(_, answer)| answer.agrees())
        .collect()
}

/// The nearest whole number, halves to the even one.
fn whole(value: &Decimal) -> Decimal {
    let up = value.round_to(0);
    let half = up.checked_add(&value.negated()).is_some_and(|gap| gap.shift(1) == 5.into());
    let odd = up.to_i128().is_some_and(|n| n % 2 != 0);
    if half && odd {
        up.checked_add(&Decimal::from(-1)).unwrap_or(up)
    } else {
        up
    }
}

/// The power of ten of the last digit written.
fn last(amount: &Amount, value: &Decimal) -> i32 {
    match &amount.quantum {
        Some(quantum) if !quantum.is_zero() => quantum.adjusted(),
        _ => value.exponent().min(0),
    }
}

fn end(
    written: &Decimal,
    source: &Decimal,
    written_as: &Amount,
    source_as: &Amount,
) -> (How, Option<Decimal>) {
    if written == source {
        return (How::Exact, Some(Decimal::ZERO));
    }
    let error = match written.checked_add(&source.negated()) {
        Some(gap) if !source.is_zero() => Some(gap.abs().divide(&source.abs(), 6)),
        _ => None,
    };
    let (last, source_last) = (last(written_as, written), last(source_as, source));
    if last < source_last {
        let more = written.round_to(source_last) == *source;
        return (if more { How::MoreDigits } else { How::Value }, error);
    }
    // "$0 billion" is what every smaller amount rounds to, so it says nothing about this one.
    if !written.is_zero() && source.round_to(last) == *written {
        return (How::Rounded, error);
    }
    (How::Value, error)
}
