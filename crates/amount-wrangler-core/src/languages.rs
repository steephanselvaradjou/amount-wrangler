//! Units and row names in other European languages, put into words the other modules know.
//!
//! `(en milliers d'euros)` becomes `(en tsd EUR)`, and `Résultat par action` becomes `Résultat per
//! share`. The rules for English then apply to both. A scale becomes "tsd", "mio" or "mrd", which
//! also say that a comma may be a decimal comma.

use std::borrow::Cow;

use crate::pattern::Rules;
use crate::patterns::{
    LANGUAGES_CURRENCIES, LANGUAGES_DILUTED, LANGUAGES_FIRST, LANGUAGES_HEADER, LANGUAGES_ROWS,
    LANGUAGES_SCALES,
};
use crate::text::is_letter;

static CELL: Rules = Rules::new(&[&LANGUAGES_FIRST, &LANGUAGES_CURRENCIES, &LANGUAGES_SCALES]);
static HEADER: Rules =
    Rules::new(&[&LANGUAGES_FIRST, &LANGUAGES_CURRENCIES, &LANGUAGES_SCALES, &LANGUAGES_HEADER]);
static ROWS: Rules = Rules::new(&[&LANGUAGES_ROWS]);

/// What most cells are made of. A cell with no other word needs none of the rules.
fn is_plain(word: &str) -> bool {
    matches!(
        word,
        "k" | "m"
            | "mm"
            | "mn"
            | "b"
            | "bn"
            | "tn"
            | "l"
            | "cr"
            | "crs"
            | "crore"
            | "crores"
            | "lakh"
            | "lakhs"
            | "lac"
            | "lacs"
            | "thousand"
            | "thousands"
            | "million"
            | "millions"
            | "billion"
            | "billions"
            | "trillion"
            | "trillions"
            | "mio"
            | "mln"
            | "mrd"
            | "tsd"
            | "rs"
            | "usd"
            | "us"
            | "eur"
            | "gbp"
            | "inr"
            | "jpy"
            | "chf"
            | "aud"
            | "cad"
            | "sgd"
            | "approx"
            | "approximately"
            | "about"
            | "around"
            | "net"
            | "gross"
            | "to"
            | "per"
            | "cent"
            | "bps"
            | "percent"
            | "nil"
            | "na"
            | "n"
            | "a"
    )
}

/// A cell, which `tidy` has been through, with units of other languages put into English.
pub fn cell_in_english(text: &str) -> Cow<'_, str> {
    let plain = text
        .split(|c| !is_letter(c))
        .all(|word| word.is_empty() || (word.len() < 14 && is_plain(&word.to_lowercase())));
    if plain {
        Cow::Borrowed(text)
    } else {
        CELL.apply(text)
    }
}

/// The same for a header, in which "€/000" is a unit too.
pub fn header_in_english(text: &str) -> Cow<'_, str> {
    HEADER.apply(text)
}

/// A row's name with the words that say it is no amount of money put into English.
pub fn row_in_english(label: &str) -> Cow<'_, str> {
    let new = ROWS.apply(label);
    let known = new.contains("per share") || new.contains("number of");
    if !known && LANGUAGES_DILUTED.is_match(&new) {
        return Cow::Borrowed("diluted");
    }
    new
}
