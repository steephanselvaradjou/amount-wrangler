//! Digits and separators to an exact number, or a reason why not.

use std::borrow::Cow;

use smallvec::SmallVec;

use crate::decimal::Decimal;
use crate::error::Error;
use crate::patterns::{NUMBERS_MARK_BEFORE, NUMBERS_SPACED};
use crate::text::quoted;
use crate::vocab::currency_of;

/// Which mark a text writes its decimals with. The other one groups thousands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecimalMark {
    /// `1,234.56`
    Dot,
    /// `1.234,56`
    Comma,
}

/// `text` with the gaps inside its numbers closed, so that one number is one token.
///
/// A plain space may also stand between two numbers, a note's and the amount's. It joins them
/// when a currency is in front, when a decimal comma follows, or when the caller gave `mark`.
pub fn join_groups(text: &str, mark: Option<DecimalMark>) -> Result<Cow<'_, str>, Error> {
    if !has_gap(text) {
        return Ok(Cow::Borrowed(text));
    }
    let mut wrong = None;
    let joined = NUMBERS_SPACED.replace_with(text, |found| {
        let written = found.name("mark");
        let whole = found.name("whole").unwrap_or("");
        let rest = found.name("rest").unwrap_or("");
        let digits: String = whole.chars().filter(char::is_ascii_digit).collect();
        let stated = mark.map(|m| if m == DecimalMark::Comma { "," } else { "." });
        if stated.is_some() && written.is_some() && written != stated {
            return found.whole().to_string();
        }
        if found.name("gap") == Some(" ") && written != Some(",") && mark.is_none() {
            let before = NUMBERS_MARK_BEFORE.find(&text[..found.start()], 0);
            let money = before.is_some_and(|(a, b)| !currency_of(text[a..b].trim()).is_empty());
            if !money && wrong.is_none() {
                let point = if written.is_some() { "." } else { "" };
                wrong = Some(Error::readings(
                    format!(
                        "{} is one number with a space in it, or two numbers: pass a decimal mark, \
                         \".\" or \",\", if it is one",
                        quoted(found.whole())
                    ),
                    vec![format!("{digits}{point}{rest}")],
                ));
            }
        }
        // Four digits or more come before the mark, so a dot here is always a decimal point.
        match (written, mark) {
            (None, _) => digits,
            (_, Some(DecimalMark::Comma)) => format!("{digits},{rest}"),
            _ => format!("{digits}.{rest}"),
        }
    });
    match wrong {
        Some(error) => Err(error),
        None => Ok(joined),
    }
}

/// Whether two digits have a space or an apostrophe between them.
fn has_gap(text: &str) -> bool {
    text.char_indices().any(|(i, c)| {
        matches!(c, '\'' | '\u{a0}' | '\u{202f}' | '\u{2009}' | ' ')
            && text[..i].ends_with(|d: char| d.is_ascii_digit())
            && text[i + c.len_utf8()..].starts_with(|d: char| d.is_ascii_digit())
    })
}

pub struct Number {
    pub value: Decimal,
    pub grouped: bool,
    /// Digits written after the decimal mark.
    pub decimals: i32,
}

/// Whether the commas stand as in 1,234,567 or 12,34,567.
fn is_grouped(text: &str) -> bool {
    let groups: SmallVec<[&str; 6]> = text.split(',').collect();
    let [first, middle @ .., last] = &groups[..] else { return false };
    let sized = |sizes: &dyn Fn(usize) -> bool, length| {
        sizes(first.len()) && last.len() == 3 && middle.iter().all(|g| g.len() == length)
    };
    !first.is_empty() && !first.starts_with('0') && (sized(&|n| n <= 3, 3) || sized(&|n| n <= 2, 2))
}

fn swapped(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == '.' {
                ','
            } else if c == ',' {
                '.'
            } else {
                c
            }
        })
        .collect()
}

/// Read `text`, which holds only digits, dots and commas.
///
/// `mark` is the decimal mark if the caller stated one. `dot_settled` says something else in the
/// text already makes a dot a decimal point. `continental`: the scale is written in a language
/// that has a decimal comma, as in "Mio.", so one dot or comma is less clear.
pub fn read_number(
    text: &str,
    mark: Option<DecimalMark>,
    dot_settled: bool,
    continental: bool,
) -> Result<Number, Error> {
    if mark == Some(DecimalMark::Comma) {
        // Swapped, a European number is an English one.
        return read(&swapped(text), text);
    }
    let count = |c| text.matches(c).count();
    let (dots, commas) = (count('.'), count(','));
    if mark.is_none() && dots + commas > 0 {
        // 1.234,56 and 1.234.567 can only be European.
        let european = dots > 0 && commas > 0 && text.rfind(',') > text.rfind('.');
        if (european && commas == 1) || (dots > 1 && commas == 0) {
            let swapped = swapped(text);
            let whole = swapped.split('.').next().unwrap_or("");
            let mut groups = whole.split(',');
            let first = groups.next().unwrap_or("");
            let western = (1..=3).contains(&first.len()) && !first.starts_with('0');
            if western && whole.contains(',') && groups.all(|g| g.len() == 3) {
                return read(&swapped, text);
            }
        }
        let (whole, fraction) = text.split_once(['.', ',']).unwrap_or((text, ""));
        let maybe_group =
            fraction.len() == 3 && (1..=3).contains(&whole.len()) && !whole.starts_with('0');
        if continental && dots + commas == 1 {
            if maybe_group {
                return Err(Error::readings(
                    format!(
                        "{} is {whole}{fraction} or {whole}.{fraction}: its scale is written in a \
                         language that has a decimal comma, so pass a decimal mark, \".\" or \",\"",
                        quoted(text)
                    ),
                    vec![format!("{whole}{fraction}"), format!("{whole}.{fraction}")],
                ));
            }
            if commas > 0 && !whole.is_empty() && !fraction.is_empty() {
                return read(&format!("{whole}.{fraction}"), text);
            }
        }
        if dots == 1 && commas == 0 && !dot_settled && maybe_group {
            return Err(Error::readings(
                format!(
                    "{} is a decimal in English and {whole}{fraction} where a dot groups \
                     thousands: pass a decimal mark, \".\" or \",\"",
                    quoted(text)
                ),
                vec![text.to_string(), format!("{whole}{fraction}")],
            ));
        }
        if commas == 1 && dots == 0 && !whole.is_empty() && (1..=2).contains(&fraction.len()) {
            return Err(Error::readings(
                format!(
                    "{} is a decimal comma or a mistyped group of digits: pass \",\" as the \
                     decimal mark if it is a decimal",
                    quoted(text)
                ),
                vec![format!("{whole}.{fraction}")],
            ));
        }
    }
    read(text, text)
}

fn read(text: &str, original: &str) -> Result<Number, Error> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let dot = whole.len() < text.len();
    if fraction.contains(['.', ',']) || (dot && fraction.is_empty()) {
        return Err(Error::not(format!(
            "{} is not a number: check its dots and commas",
            quoted(original)
        )));
    }
    let grouped = whole.contains(',');
    if grouped && !is_grouped(whole) {
        return Err(Error::not(format!(
            "{} has commas in the wrong places for 1,234,567 or 12,34,567",
            quoted(original)
        )));
    }
    Ok(Number {
        value: Decimal::grouped(whole, fraction),
        grouped,
        decimals: fraction.len() as i32,
    })
}
