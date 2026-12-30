//! Whether the figures in a text are the ones it was written from.

use crate::agree::{find_agreeing, Agreement, How, Tolerance};
use crate::decimal::Decimal;
use crate::error::Error;
use crate::find::Found;
use crate::note::{Note, NoteCode};
use crate::parse::Reader;
use crate::text::quoted;
use crate::types::{Amount, Basis};

/// Whether a source has a figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Support {
    Ok,
    /// A source has it, but see the notes.
    Assumed,
    /// No source has it.
    Missing,
    /// It cannot be read, or it is not said the way its source says it.
    Unclear,
}

impl Support {
    pub fn as_str(self) -> &'static str {
        match self {
            Support::Ok => "ok",
            Support::Assumed => "assumed",
            Support::Missing => "missing",
            Support::Unclear => "unclear",
        }
    }
}

/// One figure of a text, and whether a source has it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Checked {
    /// The figure and its place.
    pub found: Found,
    pub status: Support,
    /// The places in `sources` of those that have it, the best one first.
    pub sources: Vec<usize>,
    /// What was assumed, or why it is missing or unclear.
    pub notes: Vec<Note>,
}

impl Checked {
    /// Whether a source has it.
    pub fn is_supported(&self) -> bool {
        matches!(self.status, Support::Ok | Support::Assumed)
    }
}

/// Every amount and percentage in `text`, and whether one of `sources` has it.
///
/// For a text that somebody, or a language model, wrote from data: a figure that no source has
/// was made up, worked out, or copied wrongly. A figure may round its source, as in
/// [`crate::agrees`].
///
/// "Over €5 million" is unclear unless a source is exactly that, and so is a figure whose source
/// has the other sign, as in "a loss of €5 million", or is gross where the figure is net. Plain
/// numbers, such as "1,200 customers", are not checked.
///
/// ```
/// use amount_wrangler::{check_text, parse_amount};
/// let sources = ["€4,213,870", "12.4%"].map(|text| parse_amount(text).unwrap());
/// let text = "Revenue was €4.21 million, up 12.4% from €3.9 million.";
/// let checked = check_text(text, &sources);
/// let supported: Vec<bool> = checked.iter().map(|c| c.is_supported()).collect();
/// assert_eq!(supported, [true, true, false]);
/// ```
pub fn check_text<'a>(text: &str, sources: impl IntoIterator<Item = &'a Amount>) -> Vec<Checked> {
    // Only a header can be wrong, and there is none here.
    Reader::new().check_text(text, sources, &Tolerance::default()).unwrap_or_default()
}

impl Reader {
    /// [`check_text`] with what is known about the text, as in [`Reader::find_amounts`].
    pub fn check_text<'a>(
        &self,
        text: &str,
        sources: impl IntoIterator<Item = &'a Amount>,
        tolerance: &Tolerance,
    ) -> Result<Vec<Checked>, Error> {
        let sources: Vec<&Amount> = sources.into_iter().collect();
        let known = Known { sources, tolerance };
        Ok(self.find_amounts(text)?.into_iter().map(|found| known.check(found)).collect())
    }
}

struct Known<'a> {
    sources: Vec<&'a Amount>,
    tolerance: &'a Tolerance,
}

impl Known<'_> {
    fn check(&self, found: Found) -> Checked {
        let answer = |found, status, sources, notes| Checked { found, status, sources, notes };
        let without = |found, status, code, text: String| {
            answer(found, status, Vec::new(), vec![Note::new(code, text)])
        };
        let Some(amount) = found.reading.amount.clone() else {
            let reason = found.reading.reason.clone();
            return without(found, Support::Unclear, NoteCode::NotRead, reason);
        };
        let mut matches = self.matches(&amount);
        if !found.limit.is_empty() {
            matches.retain(|m| m.1.how == How::Exact);
            if matches.is_empty() {
                let note = format!(
                    "{} makes this a limit, and no source is exactly {}",
                    quoted(&found.limit),
                    quoted(&found.text)
                );
                return without(found, Support::Unclear, NoteCode::NotTheLimit, note);
            }
        }
        if !matches.is_empty() {
            let notes = once_each(found.reading.notes.iter().chain(&matches[0].1.notes));
            let status = if notes.is_empty() { Support::Ok } else { Support::Assumed };
            return answer(found, status, matches.iter().map(|m| m.0).collect(), notes);
        }
        let other = match amount.basis {
            Basis::Gross => Some(Basis::Net),
            Basis::Net => Some(Basis::Gross),
            Basis::Unspecified => None,
        };
        if let Some(other) = other {
            if !self.matches(&amount.clone().with_basis(other)).is_empty() {
                let (other, own) = (other.as_str(), amount.basis.as_str());
                let note = format!("a source has this figure as {other}, not {own}");
                return without(found, Support::Unclear, NoteCode::OtherBasis, note);
            }
        }
        if amount.is_range() {
            let one = |end: &Decimal| {
                let end = Amount { low: end.clone(), high: end.clone(), ..amount.clone() };
                self.matches(&end).into_iter().next()
            };
            if let (Some(low), Some(high)) = (one(&amount.low), one(&amount.high)) {
                let own = Note::new(NoteCode::TwoSources, "the ends of the range are two sources");
                let all = found.reading.notes.iter().chain(&low.1.notes).chain(&high.1.notes);
                let notes = once_each(all.chain([&own]));
                return answer(found, Support::Assumed, vec![low.0, high.0], notes);
            }
        } else if !amount.low.is_zero() {
            let opposite = amount.negated().map(|a| self.matches(&a)).unwrap_or_default();
            if !opposite.is_empty() {
                let note = "a source has this figure with the other sign".to_string();
                return without(found, Support::Unclear, NoteCode::OtherSign, note);
            }
        }
        let note = "no source has this figure".to_string();
        without(found, Support::Missing, NoteCode::Missing, note)
    }

    /// The sources that `amount` agrees with, the closest first.
    fn matches(&self, amount: &Amount) -> Vec<(usize, Agreement)> {
        // Rounding moves an amount by half of its last digit at most, so the rest need no look.
        let step = amount.quantum.clone().filter(|q| !q.is_zero()).unwrap_or(Decimal::from(1));
        let (low, high) =
            (amount.high.checked_add(&step.negated()), amount.high.checked_add(&step));
        let (Some(low), Some(high)) = (low, high) else { return Vec::new() };
        let mut out: Vec<(usize, Agreement)> = Vec::new();
        for (i, source) in self.sources.iter().enumerate() {
            if low <= source.high && source.high <= high {
                let answer = find_agreeing(amount, [*source], self.tolerance);
                out.extend(answer.into_iter().map(|(_, how)| (i, how)));
            }
        }
        out.sort_by_key(|(_, a)| (a.notes.len(), a.error.clone().unwrap_or_default()));
        out
    }
}

fn once_each<'a>(notes: impl Iterator<Item = &'a Note>) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    for note in notes {
        if !out.contains(note) {
            out.push(note.clone());
        }
    }
    out
}
