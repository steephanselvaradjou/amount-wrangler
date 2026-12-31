//! One text holding one amount, to an `Amount` or a reason why not.
//!
//! The text becomes tokens; what wraps the amount (approximate, gross or net, a sign, currency
//! marks) is peeled off the ends, and whatever is left has to be numbers with scales. Anything
//! unread is a refusal, never skipped: a skipped word is how "5 million units" becomes money.

use std::borrow::Cow;
use std::sync::OnceLock;

use smallvec::SmallVec;

use crate::decimal::Decimal;
use crate::error::Error;
use crate::header::{continental, detect_scale};
use crate::languages::cell_in_english;
use crate::note::{Note, NoteCode};
use crate::numbers::{join_groups, read_number, DecimalMark, Number};
use crate::pattern::certain;
use crate::patterns::PARSE_NORDIC;
use crate::rows::{self, covers, names_money, only_taxes, row_scale, ASSUMED_MONEY};
use crate::text::{is_space, quoted};
use crate::types::{joined, narrow, one_or_open, same_set, Amount, Basis, Scale};
use crate::vocab::{
    currency_of, is_continental, is_dollar, scale_letter, scale_word, stacked, tidy, unit_after,
    unit_letter, Currency, DOLLARS, MARKS,
};

const MAX_LENGTH: usize = 200;
const MAX_LABEL: usize = 500;
const CHINESE_DIGITS: &str = "〇零一二三四五六七八九十百千万萬億亿兆壱壹弐贰参叁肆伍陆柒捌玖拾佰仟";

/// What a `Cr` is that could be either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cr {
    Crore,
    Credit,
}

/// Read one amount, exactly, with nothing known about it but its text.
///
/// ```
/// use amount_wrangler::parse_amount;
/// assert_eq!(parse_amount("US$2.5bn").unwrap().low.to_string(), "2500000000");
/// assert_eq!(parse_amount("€1.234,56").unwrap().low.to_string(), "1234.56");
/// assert_eq!(parse_amount("(1,234)").unwrap().low.to_string(), "-1234");
/// assert!(parse_amount("1.234").is_err()); // a decimal, or a thousand and something
/// ```
pub fn parse_amount(text: &str) -> Result<Amount, Error> {
    Reader::new().read(text)
}

/// [`parse_amount`], explaining itself.
pub fn diagnose(text: &str) -> Diagnostic {
    Reader::new().diagnose(text)
}

/// How sure the answer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Status {
    /// Everything was written.
    Ok,
    /// It was read, but see the notes.
    Assumed,
    /// It has more than one sensible reading.
    Unclear,
    /// It is not one amount, or contradicts its header.
    Refused,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Assumed => "assumed",
            Status::Unclear => "unclear",
            Status::Refused => "refused",
        }
    }
}

/// What was read, or why nothing was.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Diagnostic {
    pub text: String,
    pub status: Status,
    pub amount: Option<Amount>,
    pub reason: String,
    /// For `Unclear`: what it could mean.
    pub readings: Vec<String>,
    pub notes: Vec<Note>,
}

impl Diagnostic {
    pub(crate) fn refused(text: &str, reason: String) -> Diagnostic {
        Diagnostic {
            text: text.into(),
            status: Status::Refused,
            amount: None,
            reason,
            readings: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub(crate) fn unclear(text: &str, reason: String, readings: Vec<String>) -> Diagnostic {
        Diagnostic { status: Status::Unclear, readings, ..Diagnostic::refused(text, reason) }
    }

    pub(crate) fn from_result(text: &str, result: Result<Amount, Error>) -> Diagnostic {
        match result {
            Ok(amount) => Diagnostic {
                status: if amount.confidence == 1.0 { Status::Ok } else { Status::Assumed },
                notes: amount.notes.clone(),
                amount: Some(amount),
                ..Diagnostic::refused(text, String::new())
            },
            Err(Error::Ambiguous { reason, readings }) => {
                Diagnostic::unclear(text, reason, readings)
            }
            Err(error) => Diagnostic::refused(text, error.to_string()),
        }
    }
}

/// What the caller gave as the header.
#[derive(Debug, Clone, Default)]
enum Header {
    #[default]
    None,
    Read(Result<Option<Scale>, Error>, String),
    Known(Scale),
}

/// Reads amounts with what you know about them: the header and the row they stand in, the
/// currency, the decimal mark.
///
/// One reader serves a whole column, and works its header out once.
///
/// ```
/// use amount_wrangler::Reader;
/// let column = Reader::new().header("(US$ in millions, except per share data)");
/// assert_eq!(column.read("391,035").unwrap().to_string(), "US$391.035 billion");
///
/// let row = column.row("Diluted earnings per share");
/// assert_eq!(row.read("6.08").unwrap().low.to_string(), "6.08");
/// ```
#[derive(Debug, Clone, Default)]
pub struct Reader {
    header: Header,
    label: Option<String>,
    /// The name of the column, if that does not say what is in it.
    column: Option<String>,
    basis: Basis,
    currency: Option<Currency>,
    mark: Option<DecimalMark>,
    cr: Option<Cr>,
    prepared: OnceLock<Prepared>,
}

/// What the header and the row's name come to, which is the same for each cell.
#[derive(Debug, Clone, Default)]
struct Prepared {
    scale: Option<Scale>,
    /// Nothing can be read: the header is unclear by itself, or the label is too long.
    wrong: Option<Error>,
    /// Set when the header states no scale, or may not cover this row. It matters only if the
    /// header is needed: a cell with its own scale or a percent sign is clear without it.
    header_unclear: Option<Error>,
    /// What to say if the header's scale is used.
    row_note: String,
    /// The header's scale is written as in "Mio. €", so its figures may be too.
    continental: bool,
    notes: Notes,
}

#[derive(Debug, Clone, Default)]
struct Notes(Vec<(Note, f64)>);

impl Notes {
    fn add(&mut self, code: NoteCode, text: impl Into<String>, confidence: f64) {
        let note = (Note::new(code, text), confidence);
        if !self.0.contains(&note) {
            self.0.push(note);
        }
    }
}

/// Something was assumed.
const LIKELY: f64 = 0.8;

impl Reader {
    pub fn new() -> Reader {
        Reader::default()
    }

    /// The table header the amounts stand under, as it is written.
    pub fn header(self, text: &str) -> Reader {
        let header = Header::Read(detect_scale(text), text.into());
        Reader { header, prepared: OnceLock::new(), ..self }
    }

    /// The same, already read by [`detect_scale`].
    pub fn scale(self, scale: Scale) -> Reader {
        Reader { header: Header::Known(scale), prepared: OnceLock::new(), ..self }
    }

    /// This reader for one row: headers have exceptions such as "except per share data", and the
    /// row's name says whether it is one.
    pub fn row(&self, label: &str) -> Reader {
        Reader { label: Some(label.into()), prepared: OnceLock::new(), ..self.clone() }
    }

    /// Whether the amounts are gross or net, when you know it.
    pub fn basis(self, basis: Basis) -> Reader {
        Reader { basis, ..self }
    }

    /// The currency when none is written, or when the mark (`$`, `¥`, `Rs`) could be it.
    pub fn default_currency(self, currency: Currency) -> Reader {
        Reader { currency: Some(currency), ..self }
    }

    /// Which mark is the decimal one. That settles `1.234` and `12,50`.
    pub fn decimal_mark(self, mark: DecimalMark) -> Reader {
        Reader { mark: Some(mark), ..self }
    }

    /// Settles a `Cr` that could be crore or credit.
    pub fn cr(self, cr: Cr) -> Reader {
        Reader { cr: Some(cr), ..self }
    }

    /// Read one amount.
    ///
    /// The error is [`Error::Ambiguous`] when the text has two readings, [`Error::NotAnAmount`]
    /// when it has none, and [`Error::CurrencyMismatch`] when it contradicts its header.
    pub fn read(&self, text: &str) -> Result<Amount, Error> {
        certain(|| self.read_text(text)).unwrap_or_else(|| Err(Error::too_involved(text)))
    }

    fn read_text(&self, text: &str) -> Result<Amount, Error> {
        let prepared = self.prepared.get_or_init(|| {
            certain(|| self.prepare()).unwrap_or_else(|| {
                let wrong = Error::too_involved(self.label.as_deref().unwrap_or("the header"));
                Prepared { wrong: Some(wrong), ..Prepared::default() }
            })
        });
        if let Some(wrong) = &prepared.wrong {
            return Err(wrong.clone());
        }
        let mut cell = Cell { reader: self, column: prepared, text, notes: prepared.notes.clone() };
        let mut amount = cell.read()?;
        if self.basis != Basis::Unspecified {
            if ![Basis::Unspecified, self.basis].contains(&amount.basis) {
                return Err(Error::BasisMismatch(format!(
                    "{} says {}, not {}",
                    quoted(text),
                    amount.basis.as_str(),
                    self.basis.as_str()
                )));
            }
            amount.basis = self.basis;
        }
        amount.text = text.into();
        amount.confidence = cell.notes.0.iter().map(|n| n.1).fold(1.0, f64::min);
        amount.notes = cell.notes.0.into_iter().map(|n| n.0).collect();
        Ok(amount)
    }

    /// Read a number that the program already has: its scale and currency are the header's, and its
    /// dot is the decimal point.
    pub fn read_number(&self, number: &Decimal) -> Result<Amount, Error> {
        self.clone().decimal_mark(DecimalMark::Dot).read(&number.to_string())
    }

    /// [`Reader::read`], explaining itself.
    pub fn diagnose(&self, text: &str) -> Diagnostic {
        Diagnostic::from_result(text, self.read(text))
    }

    pub(crate) fn has_currency(&self) -> bool {
        self.currency.is_some()
    }

    fn prepare(&self) -> Prepared {
        let mut out = Prepared::default();
        let scale = match &self.header {
            Header::None => None,
            Header::Known(scale) => Some(scale.clone()),
            Header::Read(Ok(Some(scale)), _) => Some(scale.clone()),
            Header::Read(Ok(None), text) => {
                out.header_unclear = Some(Error::ambiguous(format!(
                    "the header {} states no scale or currency: leave it out if the numbers are \
                     written in full",
                    quoted(text)
                )));
                None
            }
            Header::Read(Err(error), _) => {
                out.wrong = Some(error.clone());
                return out;
            }
        };
        let length = self.label.as_ref().map_or(0, |l| l.chars().count());
        if length > MAX_LABEL {
            out.wrong = Some(Error::ambiguous(format!(
                "the label is too long for one row's name ({length} characters)"
            )));
            return out;
        }
        if let (Some(column), true) = (&self.column, scale.is_some()) {
            // A row that is known to be money is that in any column.
            if !self.label.as_deref().is_some_and(names_money) {
                out.row_note = format!("{} {ASSUMED_MONEY}", quoted(column));
            }
        }
        if let Some(scale) = scale {
            out.continental = continental(&scale.text);
            out.scale = Some(self.for_row(scale, &mut out));
        }
        out
    }

    /// The header as it applies to this row.
    fn for_row(&self, mut scale: Scale, out: &mut Prepared) -> Scale {
        let label = self.label.as_deref().unwrap_or("");
        if label.trim_matches(is_space).is_empty() {
            if !scale.exceptions.is_empty() && scale.places > 0 && !only_taxes(&scale.exceptions) {
                out.notes.add(
                    NoteCode::ExceptionsNotChecked,
                    format!(
                        "the header leaves out {}: pass the row's name to check that this row is \
                         not one of them",
                        scale.exceptions.join(" and ")
                    ),
                    LIKELY,
                );
            }
            return scale;
        }
        if let Some(own) = scale_of_row(&scale, label) {
            out.notes.add(
                NoteCode::RowScale,
                format!("{} states its own scale", quoted(label)),
                1.0,
            );
            scale = own;
        }
        match covers(&scale, label) {
            Err(unclear) => {
                out.header_unclear = Some(unclear);
                scale
            }
            Ok((true, _)) => {
                if scale.places > 0 && !names_money(label) {
                    out.row_note = format!("{} {ASSUMED_MONEY}", quoted(label));
                }
                scale
            }
            Ok((false, keeps_currency)) => {
                out.notes.add(
                    NoteCode::LeftOut,
                    format!("{} is left out of the header's scale", quoted(label)),
                    1.0,
                );
                if keeps_currency {
                    Scale { places: 0, ..scale }
                } else {
                    Scale::default()
                }
            }
        }
    }
}

/// The scale in the row's own name, "Assets (in billions)", if the header states another.
fn scale_of_row(scale: &Scale, label: &str) -> Option<Scale> {
    let own = detect_scale(&row_scale(label)?).ok()??;
    if own.places == 0 || own.places == scale.places {
        return None;
    }
    let money = if own.currencies().is_empty() { scale } else { &own };
    Some(Scale {
        places: own.places,
        currency: money.currency,
        currency_options: money.currency_options.clone(),
        ..scale.clone()
    })
}

// ---- tokens --------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kinds {
    Currency,
    Number,
    Word,
    Sign,
}

#[derive(Clone, Debug)]
struct Token<'t> {
    kind: Kinds,
    text: &'t str,
    /// In small letters, with no full stop at the end.
    word: Cow<'t, str>,
}

/// Few, so that they need no memory of their own. That is what takes most of the time.
type Tokens<'t> = SmallVec<[Token<'t>; 6]>;
/// The scale words after one number.
type Run<'t> = SmallVec<[Token<'t>; 1]>;

impl Token<'_> {
    fn is_number(&self) -> bool {
        self.kind == Kinds::Number
    }

    fn is_scale(&self) -> bool {
        let word = self.text.trim_end_matches('.');
        self.kind == Kinds::Word
            && (scale_word(&self.word).is_some()
                || self.word == "hundred"
                || scale_letter(word).is_some()
                || unit_letter(word).is_some())
    }
}

/// "506 -645" may be two columns of a table; "506 - 645" and "506-645" are ranges.
fn is_two_numbers(text: &str) -> bool {
    text.match_indices('-').any(|(i, _)| {
        let before = text[..i].trim_end_matches(is_space);
        before.len() < i
            && before.ends_with(|c: char| c.is_ascii_digit())
            && text[i + 1..].starts_with(|c: char| c.is_ascii_digit())
    })
}

/// The currency mark that `text` starts with, where `before` is the character before it.
pub(crate) fn mark_at(text: &str, before: Option<char>) -> Option<usize> {
    let first = text.chars().next()?;
    if MARKS.contains(first) {
        return Some(first.len_utf8());
    }
    if before.is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if first.is_ascii_uppercase() {
        let dollars =
            ["US$", "HK$", "NZ$", "NT$", "MX$", "CA$", "AU$", "SG$", "A$", "C$", "S$", "R$"];
        if let Some(mark) = dollars.iter().find(|m| text.starts_with(**m)) {
            return Some(mark.len());
        }
    }
    let word = ["zł", "Kč"].into_iter().find(|m| text.starts_with(m))?;
    let next = text[word.len()..].chars().next();
    (!next.is_some_and(crate::text::is_word)).then_some(word.len())
}

fn tokenize<'t>(plain: &'t str, text: &str) -> Result<Tokens<'t>, Error> {
    let mut tokens = Tokens::new();
    let mut before = None;
    let mut rest = plain;
    while let Some(c) = rest.chars().next() {
        let run = |from: usize, keep: fn(char) -> bool| {
            from + rest[from..].find(|c| !keep(c)).unwrap_or(rest.len() - from)
        };
        let digits: fn(char) -> bool = |c| c.is_ascii_digit() || c == '.' || c == ',';
        let next = rest[c.len_utf8()..].chars().next();
        let (kind, end) = if let Some(end) = mark_at(rest, before) {
            (Kinds::Currency, end)
        } else if c.is_ascii_digit() || (c == '.' && next.is_some_and(|d| d.is_ascii_digit())) {
            (Kinds::Number, run(1, digits))
        } else if c.is_ascii_alphabetic() {
            let end = run(0, |c| c.is_ascii_alphabetic());
            (Kinds::Word, end + usize::from(rest[end..].starts_with('.')))
        } else if c == '/' && matches!(next, Some('-' | '=')) {
            (Kinds::Sign, 2)
        } else if "%()+~<>,-".contains(c) {
            (Kinds::Sign, 1)
        } else if is_space(c) {
            before = Some(c);
            rest = &rest[c.len_utf8()..];
            continue;
        } else {
            let shown = quoted(&c.to_string());
            return Err(Error::not(if c.is_numeric() || CHINESE_DIGITS.contains(c) {
                format!("{shown} is not a digit 0-9; other digits are not read yet")
            } else {
                format!("unexpected {shown} in {}", quoted(text))
            }));
        };
        let written = &rest[..end];
        before = written.chars().next_back();
        let word = written.trim_end_matches('.');
        let small = kind != Kinds::Word || word.bytes().all(|b| b.is_ascii_lowercase());
        let word = if small { word.into() } else { word.to_ascii_lowercase().into() };
        tokens.push(Token { kind, text: written, word });
        rest = &rest[end..];
    }
    Ok(tokens)
}

fn is_one_sided(word: &str) -> bool {
    matches!(
        word,
        "over"
            | "above"
            | "under"
            | "below"
            | "more"
            | "less"
            | "least"
            | "most"
            | "upto"
            | "up"
            | "exceeding"
            | "min"
            | "max"
            | "minimum"
            | "maximum"
            | "within"
            | "beyond"
            | "<"
            | ">"
    )
}

fn is_approximate(word: &str) -> bool {
    matches!(
        word,
        "approx"
            | "approximately"
            | "about"
            | "around"
            | "roughly"
            | "nearly"
            | "almost"
            | "circa"
            | "ca"
            | "~"
    )
}

/// A lone "gross" or "net" at either end, with or without brackets.
fn take_basis(tokens: &mut Tokens) -> Basis {
    for basis in [Basis::Gross, Basis::Net] {
        let is = |token: Option<&Token>, word: &str| token.is_some_and(|t| t.word == word);
        let length = tokens.len();
        let name = basis.as_str();
        if length >= 3
            && is(tokens.get(length - 3), "(")
            && is(tokens.get(length - 2), name)
            && is(tokens.last(), ")")
        {
            tokens.truncate(length - 3);
            return basis;
        }
        if is(tokens.last(), name) {
            tokens.pop();
            return basis;
        }
        if is(tokens.first(), name) {
            tokens.remove(0);
            return basis;
        }
    }
    Basis::Unspecified
}

fn take_approximate(tokens: &mut Tokens) -> bool {
    let length = tokens.len();
    let word = |i: usize| &*tokens[i].word;
    if length == 0 {
        return false;
    }
    let circa = match tokens[0].text {
        "c." => length > 1,
        "c" => tokens.get(1).is_some_and(|t| t.kind == Kinds::Currency), // "c£5m", and not "c5"
        _ => false,
    };
    if is_approximate(word(0)) || circa {
        tokens.remove(0);
    } else if length > 1 && word(1) == "~" && tokens[0].kind == Kinds::Currency {
        tokens.remove(1);
    } else if matches!(word(length - 1), "approx" | "approximately") {
        tokens.pop();
    } else if length > 3
        && word(length - 3) == "("
        && word(length - 1) == ")"
        && is_approximate(word(length - 2))
    {
        tokens.truncate(length - 3);
    } else {
        return false;
    }
    true
}

/// The two ends of a range, or the one amount there is.
fn split<'t>(
    mut tokens: Tokens<'t>,
    text: &str,
) -> Result<(Tokens<'t>, Option<Tokens<'t>>), Error> {
    let first = tokens.first().map_or("", |t| &*t.word);
    let (joiners, needed): (&[&str], bool) = match first {
        "between" => (&["and"], true),
        "from" => (&["to"], true),
        _ => (&["-", "to"], false),
    };
    if needed {
        tokens.remove(0);
    }
    // A dash before any number is a minus sign.
    let number = tokens.iter().position(Token::is_number).unwrap_or(tokens.len());
    let cuts: SmallVec<[usize; 2]> = (number..tokens.len())
        .filter(|&i| i > number && joiners.contains(&&*tokens[i].word))
        .collect();
    match cuts[..] {
        [] if !needed => Ok((tokens, None)),
        [cut] => {
            let after = tokens.drain(cut + 1..).collect();
            tokens.pop();
            Ok((tokens, Some(after)))
        }
        _ => Err(Error::not(format!("{} is not one amount or one range", quoted(text)))),
    }
}

/// One end of a range, or the whole amount.
struct Side<'t> {
    numbers: SmallVec<[&'t str; 2]>,
    scales: SmallVec<[Run<'t>; 1]>,
    negative: bool,
    /// Currencies its marks allow; empty if it has none.
    options: Vec<Currency>,
    percent: Option<i32>,
}

impl Side<'_> {
    /// Whether it is one number and no scale.
    fn is_bare(&self) -> bool {
        self.scales.len() == 1 && self.scales[0].is_empty()
    }
}

fn side<'t>(mut tokens: Tokens<'t>, text: &str) -> Result<Side<'t>, Error> {
    let mut negative = take_brackets(&mut tokens, text)?;
    let not_part = |token: &Token| {
        Error::not(format!("{} in {} is not part of an amount", quoted(token.text), quoted(text)))
    };
    let mut marks: SmallVec<[Token; 2]> = SmallVec::new();
    let mut signed = false;
    let numbers = tokens.iter().position(Token::is_number).unwrap_or(tokens.len());
    for first in tokens.drain(..numbers) {
        if matches!(first.text, "+" | "-") && !signed && !negative {
            signed = true;
            negative = first.text == "-";
        } else if !currency_of(first.text).is_empty() {
            marks.push(first);
        } else {
            return Err(not_part(&first));
        }
    }
    while tokens.last().is_some_and(|t| !t.is_number() && !currency_of(t.text).is_empty()) {
        marks.extend(tokens.pop());
    }
    if tokens.is_empty() {
        return Err(Error::not(format!("no number on one side of {}", quoted(text))));
    }
    if marks.iter().enumerate().any(|(i, m)| marks[..i].iter().any(|n| n.text == m.text)) {
        return Err(Error::not(format!("{} repeats its currency", quoted(text))));
    }
    let mut options = Vec::new();
    for mark in &marks {
        options = narrowed(&options, &currency_of(mark.text), text)?;
    }

    let mut out = Side {
        numbers: SmallVec::new(),
        scales: SmallVec::new(),
        negative,
        options,
        percent: None,
    };
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].text == "," || tokens[i].word == "and" {
            // Joins parts: "1 crore, 25 lakh". Never first, never last, never after a bare number.
            if out.scales.last().is_none_or(|run| run.is_empty()) || i + 1 == tokens.len() {
                return Err(Error::not(format!(
                    "unexpected {} in {}",
                    quoted(tokens[i].text),
                    quoted(text)
                )));
            }
            i += 1;
        }
        if !tokens[i].is_number() {
            return Err(not_part(&tokens[i]));
        }
        out.numbers.push(tokens[i].text);
        i += 1;
        let run: Run = tokens[i..].iter().take_while(|t| t.is_scale()).cloned().collect();
        i += run.len();
        let scaled = !run.is_empty();
        out.scales.push(run);
        let (percent, used) = percent(&tokens[i..]);
        out.percent = percent;
        i += used;
        if used > 0
            && (i < tokens.len() || scaled || out.numbers.len() > 1 || !out.options.is_empty())
        {
            return Err(Error::not(format!(
                "{} mixes a percentage with something else",
                quoted(text)
            )));
        }
    }
    Ok(out)
}

/// Accounting brackets, removed in place: true if there were any.
fn take_brackets(tokens: &mut Tokens, text: &str) -> Result<bool, Error> {
    let at: SmallVec<[usize; 2]> =
        (0..tokens.len()).filter(|&i| matches!(tokens[i].text, "(" | ")")).collect();
    let (open, close) = match at[..] {
        [] => return Ok(false),
        [open, close] if tokens[open].text == "(" && tokens[close].text == ")" => (open, close),
        _ => {
            return Err(Error::not(format!("the brackets in {} do not match", quoted(text))));
        }
    };
    let signed = |t: &Token| matches!(t.text, "+" | "-");
    let inside = &tokens[open + 1..close];
    let mut outside = tokens[..open].iter().chain(&tokens[close + 1..]);
    if !inside.iter().any(Token::is_number)
        || inside.iter().any(signed)
        || outside.any(|t| t.is_number() || signed(t))
    {
        return Err(Error::not(format!(
            "the brackets in {} are not around one amount",
            quoted(text)
        )));
    }
    tokens.remove(close);
    tokens.remove(open);
    Ok(true)
}

/// The unit these tokens start with, as a power of ten of one percent, and its length.
fn percent(tokens: &[Token]) -> (Option<i32>, usize) {
    let word = |i: usize| tokens.get(i).map_or("", |t| &*t.word);
    match (word(0), word(1)) {
        ("%" | "percent" | "pct", _) => (Some(0), 1),
        ("bps" | "bp", _) => (Some(-2), 1),
        ("per", "cent") => (Some(0), 2),
        ("basis", "points" | "point") => (Some(-2), 2),
        _ => (None, 0),
    }
}

fn narrowed(a: &[Currency], b: &[Currency], text: &str) -> Result<Vec<Currency>, Error> {
    let shared = narrow(a, b);
    if shared.is_empty() && !a.is_empty() && !b.is_empty() {
        return Err(Error::not(format!("{} has two different currencies", quoted(text))));
    }
    Ok(shared)
}

// ---- values --------------------------------------------------------------------------------

/// One text, being read.
struct Cell<'a> {
    reader: &'a Reader,
    column: &'a Prepared,
    text: &'a str,
    notes: Notes,
}

/// Whether these are all that "$" can be, and the text has that sign and no word for it.
fn open_dollars(options: &[Currency], text: &str) -> bool {
    options.len() == DOLLARS.len() && same_set(options, &DOLLARS) && text.contains(['$', '＄'])
}

impl Cell<'_> {
    fn not(&self, reason: &str) -> Error {
        Error::not(format!("{} {reason}", quoted(self.text)))
    }

    fn is_scaled(&self) -> bool {
        self.column.scale.as_ref().is_some_and(|s| s.places > 0)
    }

    fn read(&mut self) -> Result<Amount, Error> {
        let text = self.text;
        if text.len() > MAX_LENGTH {
            let length = text.chars().count();
            if length > MAX_LENGTH {
                return Err(Error::not(format!("too long for one amount ({length} characters)")));
            }
        }
        let tidied = tidy(text);
        if is_two_numbers(&tidied) {
            return Err(Error::ambiguous(format!(
                "{} is a range or two numbers: write a range with a space on both sides of its \
                 dash, or on neither",
                quoted(text)
            )));
        }
        let behind = unit_after(&tidied);
        let plain = cell_in_english(&behind);
        let plain = join_groups(&plain, self.reader.mark)?;
        let mut tokens = tokenize(&plain, text)?;
        if !tokens.iter().any(Token::is_number) {
            return Err(Error::not(format!("no number in {}", quoted(text))));
        }
        let plus = tokens.last().is_some_and(|t| t.text == "+");
        if plus || tokens.iter().any(|t| is_one_sided(&t.word)) {
            return Err(self.not("is a limit on an amount, not an amount"));
        }
        if tokens.iter().any(|t| matches!(&*t.word, "dr" | "debit")) {
            return Err(self.not("is a debit: whether that is negative depends on the account"));
        }

        let basis = take_basis(&mut tokens);
        let approximate = take_approximate(&mut tokens);
        // ₹500/-: "and no paise"
        if tokens.last().is_some_and(|t| matches!(t.text, "/-" | "/=")) {
            if self.is_scaled() {
                return Err(Error::ambiguous(format!(
                    "{} is written out in full, but its header states a scale",
                    quoted(text)
                )));
            }
            tokens.pop();
        }
        let (first, second) = split(tokens, text)?;
        let first = side(first, text)?;
        let amount = match second {
            Some(second) => self.range(first, side(second, text)?)?,
            None => self.single(first)?,
        };
        Ok(Amount { approximate, basis, ..amount })
    }

    /// Whether anything says this is money, so a lone L is lakh and not litres.
    fn is_money(&self, options: &[Currency]) -> bool {
        !options.is_empty()
            || self.reader.currency.is_some()
            || self.column.scale.as_ref().is_some_and(|s| !s.currencies().is_empty())
    }

    fn is_dot_settled(&self, options: &[Currency]) -> bool {
        let codes = ["INR", "PKR", "NPR", "LKR", "MUR", "SCR", "GBP"];
        self.is_scaled()
            || (!options.is_empty() && options.iter().all(|c| codes.contains(&c.as_str())))
    }

    /// The power of ten of the scale words after one number.
    fn exponent(
        &mut self,
        run: &[Token],
        number: &Number,
        money: bool,
        alone: bool,
    ) -> Result<i32, Error> {
        let words: SmallVec<[&str; 2]> = run.iter().map(|t| t.text.trim_end_matches('.')).collect();
        let wrong = || Error::not(format!("{} is not a scale", quoted(&words.join(" "))));
        let word = match words[..] {
            [first, second] => return stacked(first, second).ok_or_else(wrong),
            [word] if run[0].word != "hundred" => word,
            _ => return Err(wrong()),
        };
        if run[0].word == "cr" {
            return self.cr(number, word, alone);
        }
        if let Some(places) = scale_letter(word) {
            return Ok(places);
        }
        if let Some((places, unit)) = unit_letter(word) {
            if matches!(word, "t" | "T") && PARSE_NORDIC.is_match(self.text) {
                return Err(Error::ambiguous(format!(
                    "{} in {} is thousands in Nordic reports and trillions in English: write the \
                     full word",
                    quoted(word),
                    quoted(self.text)
                )));
            }
            if money || !alone {
                return Ok(places);
            }
            return Err(Error::readings(
                format!(
                    "{} in {} is a scale or {unit}: write a currency or the full word",
                    quoted(word),
                    quoted(self.text)
                ),
                vec![number.value.shift(places).to_string(), format!("{} {unit}", number.value)],
            ));
        }
        scale_word(&run[0].word).ok_or_else(wrong)
    }

    fn cr(&mut self, number: &Number, word: &str, alone: bool) -> Result<i32, Error> {
        match self.reader.cr {
            Some(Cr::Credit) => {
                self.notes.add(NoteCode::ReadAsCredit, "Cr was read as a credit", 1.0);
                return Ok(0);
            }
            Some(Cr::Crore) => return Ok(7),
            None => {}
        }
        if alone && (number.decimals == 2 || word == "CR") {
            if number.grouped && number.decimals == 2 {
                return Err(Error::readings(
                    format!(
                        "Cr in {} is crore, or credit as bank statements write it: say which it is",
                        quoted(self.text)
                    ),
                    vec![number.value.shift(7).to_string(), format!("{} credit", number.value)],
                ));
            }
            self.notes.add(
                NoteCode::ReadAsCrore,
                format!("{word} was read as crore, not credit"),
                LIKELY,
            );
        }
        Ok(7)
    }

    fn is_continental(&self, run: &[Token]) -> bool {
        if run.is_empty() {
            self.column.continental
        } else {
            run.iter().any(|t| is_continental(&t.word))
        }
    }

    /// The value and the size of its last written digit, before any header scale.
    fn value(
        &mut self,
        side: &Side,
        money: bool,
        settled: bool,
    ) -> Result<(Decimal, Decimal), Error> {
        let mut last: Option<i32> = None;
        let mut total: Option<Decimal> = None;
        let mut quantum = Decimal::ten_to(0);
        let alone = side.numbers.len() == 1;
        for (index, (digits, run)) in side.numbers.iter().zip(&side.scales).enumerate() {
            let number = read_number(
                digits,
                self.reader.mark,
                settled || !run.is_empty() || side.percent.is_some(),
                side.percent.is_none() && self.is_continental(run),
            )?;
            if run.is_empty() && !alone {
                return Err(Error::ambiguous(format!(
                    "{} in {} has no scale: the rest of the amount, or more of the scale before \
                     it?",
                    quoted(digits),
                    quoted(self.text)
                )));
            }
            let places =
                if run.is_empty() { 0 } else { self.exponent(run, &number, money, alone)? };
            let value = number.value.shift(places);
            if last.is_some_and(|last| places >= last || value >= Decimal::ten_to(last)) {
                let text = quoted(self.text);
                return Err(Error::not(format!("the parts of {text} do not add up to one amount")));
            }
            if number.decimals > 0 && index + 1 < side.numbers.len() {
                return Err(self.not("looks like two amounts"));
            }
            last = Some(places);
            quantum = Decimal::ten_to(places - number.decimals);
            total = Some(match total {
                Some(sum) => sum.checked_add(&value).ok_or(Error::TooFarApart)?,
                None => value,
            });
        }
        let total = total.unwrap_or_default();
        Ok((if side.negative { total.negated() } else { total }, quantum))
    }

    fn single(&mut self, side: Side) -> Result<Amount, Error> {
        if let Some(percent) = side.percent {
            let (value, quantum) = self.value(&side, false, false)?;
            if self.is_scaled() {
                self.notes.add(
                    NoteCode::PercentNotScaled,
                    "a percentage is not scaled by the header",
                    1.0,
                );
            }
            let value = value.shift(percent);
            return Ok(Amount::percent(value.clone(), value, quantum.moved(percent)));
        }
        let money = self.is_money(&side.options);
        let settled = self.is_dot_settled(&side.options);
        let (mut value, mut quantum) = self.value(&side, money, settled)?;
        if side.is_bare() {
            let places = self.under_header()?;
            (value, quantum) = (value.shift(places), quantum.moved(places));
        } else {
            self.own_scale(&side.scales);
        }
        self.amount(value.clone(), value, side.options, quantum)
    }

    fn amount(
        &mut self,
        low: Decimal,
        high: Decimal,
        options: Vec<Currency>,
        quantum: Decimal,
    ) -> Result<Amount, Error> {
        let (currency, currency_options) = self.currency(options)?;
        let quantum = Some(quantum);
        Ok(Amount { high, currency, currency_options, quantum, ..Amount::of(low, None) })
    }

    /// The power of ten that the header gives a number without a scale.
    fn under_header(&mut self) -> Result<i32, Error> {
        if let Some(unclear) = &self.column.header_unclear {
            return Err(unclear.clone());
        }
        let Some(scale) = &self.column.scale else { return Ok(0) };
        if scale.places > 0 && !self.column.row_note.is_empty() {
            self.notes.add(NoteCode::AssumedMoney, &self.column.row_note, LIKELY);
        }
        match i32::try_from(scale.places) {
            Ok(places) if places <= 1_000 => Ok(places),
            _ => Err(Error::Setting(format!("a scale of {} places is too large", scale.places))),
        }
    }

    fn own_scale(&mut self, scales: &[Run]) {
        if self.is_scaled() {
            let run = scales.last().map_or(&[][..], |run| run.as_slice());
            let written: Vec<_> = run.iter().map(|t| t.text).collect();
            let written = written.join(" ");
            self.notes.add(
                NoteCode::OwnScale,
                format!("the cell's own scale ({written}) was used, not the header's"),
                LIKELY,
            );
        }
    }

    fn currency(
        &mut self,
        mut options: Vec<Currency>,
    ) -> Result<(Option<Currency>, Vec<Currency>), Error> {
        let mut any = open_dollars(&options, self.text);
        if let Some(header) = &self.column.scale {
            let stated = header.currencies();
            let mut shared = narrow(&options, stated);
            if shared.is_empty() && !options.is_empty() && !stated.is_empty() {
                // "$5" under "CLP in millions", or "CLP 5" under "$ in millions"
                let theirs = open_dollars(stated, &header.text);
                let own = if any { stated } else { &options };
                if (any || theirs) && own.iter().all(is_dollar) {
                    shared = own.to_vec();
                }
            } else {
                any |= options.is_empty() && open_dollars(stated, &header.text);
            }
            if shared.is_empty() && !options.is_empty() && !stated.is_empty() {
                let few = |all: &[Currency]| joined(&all[..all.len().min(3)], "/");
                return Err(Error::CurrencyMismatch(format!(
                    "{} is in {}, but its header says {}",
                    quoted(self.text),
                    few(&options),
                    few(stated)
                )));
            }
            options = shared;
        }
        if let (Some(default), true) = (self.reader.currency, options.len() != 1) {
            if options.is_empty() {
                self.notes.add(
                    NoteCode::DefaultCurrency,
                    format!("no currency written: {default} by default"),
                    LIKELY,
                );
                options = vec![default];
            } else if options.contains(&default)
                || (any && options.len() > 1 && is_dollar(&default))
            {
                options = vec![default];
            }
        }
        if options.len() > 1 {
            self.notes.add(
                NoteCode::OpenCurrency,
                format!("the currency is open: {}", joined(&options, ", ")),
                0.5,
            );
        }
        Ok(one_or_open(options))
    }

    fn range<'t>(&mut self, mut low: Side<'t>, high: Side<'t>) -> Result<Amount, Error> {
        if low.negative || high.negative {
            let text = quoted(self.text);
            return Err(Error::not(format!("{text}: ranges of negative amounts are not read")));
        }
        let options = narrowed(&low.options, &high.options, self.text)?;

        if low.percent.is_some() || high.percent.is_some() {
            let Some(percent) =
                high.percent.filter(|_| options.is_empty() && low.is_bare() && high.is_bare())
            else {
                return Err(self.not("mixes a percentage with an amount"));
            };
            let first = *low.percent.get_or_insert(percent);
            let a = self.value(&low, false, false)?.0.shift(first);
            let (b, quantum) = self.value(&high, false, false)?;
            let b = b.shift(percent);
            self.ascending(&a, &b)?;
            return Ok(Amount::percent(a, b, quantum.moved(percent)));
        }

        let (bare_low, bare_high) = (low.is_bare(), high.is_bare());
        let money = self.is_money(&options);
        let settled = self.is_dot_settled(&options) || !(bare_low && bare_high);
        if bare_high && !bare_low {
            let text = quoted(self.text);
            return Err(Error::ambiguous(format!("the second number in {text} has no scale")));
        }
        if bare_low && !bare_high {
            self.share_scale(&mut low, &high, settled)?;
        }
        let (mut a, _) = self.value(&low, money, settled)?;
        let (mut b, mut last) = self.value(&high, money, settled)?;
        if bare_low && bare_high {
            let is_year = |n: &str| {
                n.len() == 4
                    && (n.starts_with("19") || n.starts_with("20"))
                    && n.bytes().all(|c| c.is_ascii_digit())
            };
            let years = is_year(low.numbers[0]) && is_year(high.numbers[0]);
            if years && options.is_empty() && self.column.scale.is_none() {
                let text = quoted(self.text);
                return Err(Error::ambiguous(format!("{text} looks like two years")));
            }
            let places = self.under_header()?;
            (a, b, last) = (a.shift(places), b.shift(places), last.moved(places));
        } else {
            self.own_scale(&high.scales);
        }
        self.ascending(&a, &b)?;
        self.amount(a, b, options, last)
    }

    /// `50-60k` shares its scale; `₹50,000 - 1 lakh` does not.
    ///
    /// A currency on both sides, as in `$5 to $10 million`, leaves a doubt: people mean 5
    /// million, but a program that writes each end by itself means $5. Reports that write it so
    /// have ends close together, so far apart is unclear, and close is read with a note.
    fn share_scale<'t>(
        &mut self,
        low: &mut Side<'t>,
        high: &Side<'t>,
        settled: bool,
    ) -> Result<(), Error> {
        let continental = self.is_continental(&high.scales[0]);
        let read = |s: &Side| {
            read_number(s.numbers[0], self.reader.mark, settled, continental).map(|n| n.value)
        };
        let (first, second) = (read(low)?, read(high)?);
        if first < second {
            if !low.options.is_empty() && !high.options.is_empty() && !first.is_zero() {
                // Within ten times of each other.
                if second > first.shift(1) {
                    return Err(Error::ambiguous(format!(
                        "the first number in {} has a currency and no scale: it may be written out \
                         in full, or share the second's scale",
                        quoted(self.text)
                    )));
                }
                self.notes.add(
                    NoteCode::SharedScale,
                    "the first number was taken to share the second's scale",
                    LIKELY,
                );
            }
            low.scales = high.scales[..1].into();
        } else if first < Decimal::from(1000) || self.is_scaled() {
            return Err(Error::ambiguous(format!(
                "the first number in {} has no scale and cannot share the second's",
                quoted(self.text)
            )));
        }
        Ok(())
    }

    fn ascending(&self, low: &Decimal, high: &Decimal) -> Result<(), Error> {
        if low >= high {
            return Err(self.not("does not run from a smaller to a larger amount"));
        }
        Ok(())
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}: {}", quoted(&self.text), self.status.as_str())?;
        if let Some(amount) = &self.amount {
            write!(f, "\n  read as {amount}")?;
        }
        if !self.reason.is_empty() {
            write!(f, "\n  {}", self.reason)?;
        }
        if !self.readings.is_empty() {
            write!(f, "\n  could be: {}", self.readings.join("; "))?;
        }
        self.notes.iter().try_for_each(|note| write!(f, "\n  note: {note}"))
    }
}

// ---- for texts and columns -----------------------------------------------------------------------------

impl Reader {
    /// What the header says, or that it says nothing.
    pub(crate) fn given_scale(&self) -> Result<Option<Scale>, Error> {
        match &self.header {
            Header::None => Ok(None),
            Header::Known(scale) => Ok(Some(scale.clone())),
            Header::Read(read, text) => read.clone()?.map(Some).ok_or_else(|| {
                let text = quoted(text);
                Error::ambiguous(format!("the header {text} states no scale or currency"))
            }),
        }
    }

    pub(crate) fn has_header(&self) -> bool {
        !matches!(self.header, Header::None)
    }

    /// This reader for a column of this name.
    pub(crate) fn under_column(self, name: &str) -> Reader {
        // "HK$'000" says what is in it, in its own way.
        let states = || matches!(detect_scale(name), Ok(Some(scale)) if scale.places > 0);
        let unknown = rows::column(name) == rows::Column::Unknown && !states();
        Reader { column: unknown.then(|| name.into()), prepared: OnceLock::new(), ..self }
    }

    /// This reader with another header, or with none.
    pub(crate) fn with_scale(self, scale: Option<Scale>) -> Reader {
        let header = scale.map_or(Header::None, Header::Known);
        Reader { header, prepared: OnceLock::new(), ..self }
    }

    /// This reader without its header, and what the header says: the unit of a whole text.
    pub(crate) fn for_text(&self) -> Result<(Reader, Option<Scale>), Error> {
        if let Header::Read(Ok(None), text) = &self.header {
            return Err(Error::Setting(format!("{} does not state a scale", quoted(text))));
        }
        let unit = self.given_scale()?;
        let currency = self.currency.or(unit.as_ref().and_then(|u| u.currency));
        Ok((Reader { label: None, currency, ..self.clone().with_scale(None) }, unit))
    }
}
