//! Whether a table header's scale reaches one row, judged from the row's name.

use std::collections::HashSet;

use crate::error::Error;
use crate::languages::{header_in_english, row_in_english};
use crate::pattern::Pattern;
use crate::patterns::*;
use crate::text::{is_space, quoted};
use crate::types::Scale;
use crate::vocab::{currency_of, scale_letter, scale_word, tidy, unit_letter};

/// The note on a row that no word below places.
pub const ASSUMED_MONEY: &str = "was taken to be an amount of money, as its header says";

/// Whether the header's scale applies to the row `label`, and whether its currency does.
pub fn covers(scale: &Scale, label: &str) -> Result<(bool, bool), Error> {
    static SHARES: Pattern = Pattern::search(r"(?i)\bshares?\b");
    let item = item(label);
    let label = item.as_str();
    let left_out: Vec<_> = scale.exceptions.iter().map(|part| row_in_english(part)).collect();
    let left_out = left_out.join(" ");
    let header = || quoted(&scale.text);
    let scaled = scale.places > 0;
    if scaled && !label.is_empty() && ROWS_UNDER_HEADING.is_match(label) {
        return Err(Error::ambiguous(format!(
            "{} is usually earnings per share or a number of shares: pass the heading above it as \
             part of the label",
            quoted(label)
        )));
    }
    if ROWS_PER_SHARE.is_match(label) {
        // "except share data" is meant to cover per share data too.
        if ROWS_PER_SHARE.is_match(&left_out) || SHARES.is_match(&left_out) {
            return Ok((false, true));
        }
        if scaled {
            return Err(Error::ambiguous(format!(
                "{} is a per share figure and the header {} does not say whether its scale covers \
                 those",
                quoted(label),
                header()
            )));
        }
        return Ok((true, true));
    }
    if left_out.is_empty() {
        return money_row(scale, label);
    }
    let without_per_share = ROWS_PER_SHARE.replace(&left_out, " ");
    if ROWS_SHARES.is_match(&without_per_share) && ROWS_SHARES.is_match(label) {
        let counts = ROWS_SHARE_COUNT.is_match(label);
        if ROWS_SHARE_MONEY.is_match(label) && !counts {
            return money_row(scale, label);
        }
        if ROWS_SHARES_SCALED.is_match(&left_out) {
            return Err(Error::ambiguous(format!(
                "{} may be a number of shares, which have a scale of their own in the header {}",
                quoted(label),
                header()
            )));
        }
        if counts {
            return Ok((false, false));
        }
        return Err(Error::ambiguous(format!(
            "{} may be a number of shares, which the header {} leaves out",
            quoted(label),
            header()
        )));
    }
    static BETWEEN: Pattern = Pattern::search(r",|&|\band\b");
    let words = stems(label);
    let small = without_per_share.to_lowercase();
    for phrase in BETWEEN.replace(&small, "\n").split('\n') {
        let filler =
            ["data", "amount", "information", "figure", "and", "the", "for", "or", "share"];
        let mut needed = stems(phrase);
        needed.retain(|w| !filler.contains(&w.as_str()));
        if needed.is_empty() || !needed.is_subset(&words) {
            continue;
        }
        if ROWS_LEFT_OUT.is_match(phrase)
            || ROWS_NOT_MONEY.is_match(phrase)
            || ROWS_COUNTED.is_match(phrase)
        {
            return Ok((false, false));
        }
        return Err(Error::ambiguous(format!(
            "the header {} leaves out {}: {} may be such a row, or the header may only say how its \
             figures were worked out",
            header(),
            quoted(phrase.trim()),
            quoted(label)
        )));
    }
    money_row(scale, label)
}

fn money_row(scale: &Scale, label: &str) -> Result<(bool, bool), Error> {
    if scale.places > 0 && is_other_kind(label) {
        return Err(Error::ambiguous(format!(
            "{} is not an amount of money, or is one of a single share: the scale in {} may not \
             reach it",
            quoted(label),
            quoted(&scale.text)
        )));
    }
    Ok((true, true))
}

/// What a column's name says of the figures in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Column {
    /// They are amounts, or the name only says when or for whom: "2025", "Group".
    Money,
    /// Nothing that is known here.
    Unknown,
    /// A ratio, a rate, a count, a figure per share, or no figures at all: "Notes", "Year".
    Other,
}

pub fn column(name: &str) -> Column {
    let name = name.replace('_', " ");
    let name = name.as_str();
    let named = item(name);
    let counts = ROWS_SHARE_COUNT.is_match(&named) && !ROWS_SHARE_MONEY.is_match(&named);
    if is_other_kind(&named)
        || ROWS_PER_SHARE.is_match(&named)
        || counts
        || COLUMN_OTHER.is_match(&tidy(name))
    {
        return Column::Other;
    }
    let words = || name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let is_plain = |word: &str| {
        COLUMN_PLAIN.is_match(word)
            || ROWS_WEAK.is_match(word)
            || !currency_of(word).is_empty()
            || scale_word(&word.to_lowercase()).is_some()
            || scale_letter(word).is_some()
            || unit_letter(word).is_some()
    };
    if names_money(name)
        || words().all(|word| COLUMN_PLAIN.is_match(word))
        || (words().all(is_plain) && !ROWS_DOUBTFUL.is_match(&named))
    {
        Column::Money
    } else {
        Column::Unknown
    }
}

fn is_other_kind(label: &str) -> bool {
    ROWS_NOT_MONEY.is_match(label) || ROWS_COUNTED.is_match(label) || is_ratio(label)
}

/// The part of a row's name that may state a scale of its own, as in "Assets (in billions)".
pub fn row_scale(label: &str) -> Option<String> {
    let label = tidy(label);
    let label = header_in_english(&label);
    let found = ROWS_OWN_SCALE.groups(&label, 0)?;
    found.get(1).filter(|g| !g.is_empty()).or(found.get(2)).map(String::from)
}

/// The row's name without footnote marks and without what only describes the item.
fn item(label: &str) -> String {
    static SHARES: Pattern = Pattern::search(r"(?i)\bshares\b");
    let label = tidy(label);
    let label = row_in_english(&label);
    let label = ROWS_FOOTNOTE.replace(&label, "");
    let label = ROWS_ABOUT.replace(&label, " ");
    let label = ROWS_USED_FOR.replace(&label, "");
    let label = label.trim_matches(is_space);
    if ROWS_COUNTS_GIVEN.is_match(label) {
        return "stock".into();
    }
    if let Some(stock) = ROWS_STOCK.groups(label, 0) {
        let item = stock.name("item").unwrap_or("");
        if !ROWS_SHARE_COUNT.is_match(item) {
            // "Common shares, $0.20 par value" is what they were paid in at, not how many.
            return SHARES.replace(item, "stock").trim().into();
        }
    }
    label.into()
}

/// Whether the row is one figure measured against another: "Debt/Equity", "Capex to sales".
fn is_ratio(label: &str) -> bool {
    static TO: Pattern = Pattern::search(r"(?i)-to-");
    let label = TO.replace(label, " to ");
    if ROWS_PAIR.is_match(&label) {
        return true;
    }
    if let Some(found) = ROWS_TO_FIGURE.groups(&label, 0) {
        return !ROWS_MOVES.is_match(found.name("above").unwrap_or(""));
    }
    let Some(found) = ROWS_RATIO.groups(&label, 0) else { return false };
    let last = |end: &str| {
        let words = found.name(end).unwrap_or("").to_lowercase();
        words.split_whitespace().last().unwrap_or("").trim_end_matches('s').to_string()
    };
    let (above, below) = (last("above"), last("below"));
    // What a ratio is not usually measured against: "Income/expenses" is two sides of one row.
    let not_below =
        ["cost", "expense", "expenditure", "liability", "liabilitie", "payable", "provision"];
    // Figures that are written beside each other as two names of one row: "Revenue / income".
    let alike: [&[&str]; 6] = [
        &["sales", "revenue", "turnover", "income", "earning", "profit", "interest"],
        &["debt", "borrowing", "loan", "advance", "credit", "deposit"],
        &["equity", "capital", "worth"],
        &["asset", "liabilitie", "liability"],
        &["cost", "expense", "expenditure"],
        &["receivable", "payable", "advance"],
    ];
    !not_below.contains(&below.as_str())
        && !alike.iter().any(|a| a.contains(&above.as_str()) && a.contains(&below.as_str()))
}

/// Whether the row's name says that it holds an amount of money, and nothing in it doubts it.
pub fn names_money(label: &str) -> bool {
    let label = item(label);
    says_money(&label)
        && is_named_after_money(&label)
        && !(ROWS_DOUBTFUL.is_match(&label)
            || (ROWS_SHARE_COUNT.is_match(&label) && !ROWS_SHARE_MONEY.is_match(&label))
            || ROWS_RATIO.is_match(&label)
            || (ROWS_SPLIT.is_match(&label) && !ROWS_MOVES.is_match(&label)))
}

/// Whether the noun of the name, or of one of its parts, may be an amount of money. "Sales reps" has a
/// word of money too, and is a number of people.
fn is_named_after_money(label: &str) -> bool {
    let parts = ROWS_PARTS.replace(label, "\n");
    let mut any = false;
    for part in parts.split('\n') {
        let part = ROWS_HEAD_ENDS.replace(part, "");
        let mut words = part.split(|c: char| !(c.is_alphabetic() || c == '-'));
        let Some(noun) = words.rfind(|w| w.chars().count() > 1) else { continue };
        any = true;
        if ROWS_MONEY.is_match(noun) || ROWS_PLAIN.is_match(noun) || ROWS_HEADS.is_match(noun) {
            return true;
        }
    }
    !any
}

/// Whether one word is only used of money, or all of them are at home there.
fn says_money(label: &str) -> bool {
    let all = ROWS_MONEY.all(label);
    if all.iter().any(|word| !ROWS_WEAK.is_match(word.whole())) {
        return true;
    }
    let rest = ROWS_MONEY.replace(label, " ");
    let mut words = rest.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    !all.is_empty() && words.all(|word| ROWS_PLAIN.is_match(word))
}

/// Whether the exceptions are taxes, as in "excluding GST": that describes every row.
pub fn only_taxes(exceptions: &[String]) -> bool {
    exceptions.iter().all(|e| {
        ROWS_TAXES.is_match(e) && !ROWS_LEFT_OUT.is_match(e) && !ROWS_NOT_MONEY.is_match(e)
    })
}

/// The words, with a plural "s" off, so "ratios" covers "Current ratio".
fn stems(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .map(|w| if w.len() > 3 { w.strip_suffix('s').unwrap_or(w) } else { w }.to_string())
        .collect()
}
