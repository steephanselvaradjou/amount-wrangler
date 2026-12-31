//! What a table header or note says about scale: `(US$ in millions)`, `£'000`, `₹ crore`.

use crate::error::Error;
use crate::languages::header_in_english;
use crate::pattern::{certain, gave_up, Pattern};
use crate::patterns::*;
use crate::rows::names_money;
use crate::text::{is_space, one_spaced, quoted};
use crate::types::{one_or_open, Scale};
use crate::vocab::{
    currency_of, is_code, is_continental, is_unsure, scale_letter, scale_word, stacked, stacks,
    tidy, unit_letter, Currency,
};

const MAX_LENGTH: usize = 2000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Zeros,
    Times,
    Currency,
    /// Something like a currency: `USD$`, `B$`.
    BadCurrency,
    Number,
    Word,
    Other,
}

#[derive(Clone, Copy, Debug)]
struct Token<'t> {
    kind: Kind,
    text: &'t str,
}

impl Token<'_> {
    fn is_currency(&self) -> bool {
        !currency_of(self.text).is_empty()
    }

    /// In small letters, with no full stop at the end.
    fn word(&self) -> String {
        self.text.to_lowercase().trim_end_matches('.').to_string()
    }

    fn is_short(&self) -> bool {
        let word = self.text.trim_end_matches('.');
        self.kind == Kind::Zeros
            || matches!(word, "cr" | "Cr" | "CR" | "cR" | "k" | "K")
            || scale_letter(word).is_some()
            || unit_letter(word).is_some()
    }
}

/// A scale that counts wherever it stands. "Cr" alone may be credit.
fn is_strong(word: &str) -> bool {
    !matches!(word, "cr" | "k") && scale_word(word).is_some()
}

/// After "₹ in", these say the numbers are written out in full.
fn is_in_full(word: &str) -> bool {
    matches!(
        word,
        "full" | "units" | "unit" | "actuals" | "actual" | "absolute" | "whole" | "figures"
    )
}

fn is_count(word: &str) -> bool {
    matches!(
        word,
        "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
            | "eight"
            | "nine"
            | "ten"
            | "tens"
            | "eleven"
            | "twelve"
            | "fifteen"
            | "twenty"
            | "thirty"
            | "forty"
            | "fifty"
            | "sixty"
            | "seventy"
            | "eighty"
            | "ninety"
            | "hundred"
            | "hundreds"
            | "million"
            | "millions"
            | "crore"
            | "crores"
            | "lakh"
            | "lakhs"
            | "thousand"
            | "thousands"
    )
}

/// Words that may stand in a clause that says nothing but the unit: "Unit: 100 million yen".
fn is_in_unit(word: &str) -> bool {
    matches!(word, "in" | "unit" | "units" | "expressed" | "stated" | "presented" | "reported")
}

fn is_around_unit(word: &str) -> bool {
    matches!(
        word,
        "of" | "all"
            | "are"
            | "amount"
            | "amounts"
            | "figure"
            | "figures"
            | "value"
            | "values"
            | "the"
    )
}

/// What may follow a currency at the end of a header and is no unit: "INR audited".
fn is_no_unit(word: &str) -> bool {
    matches!(
        word,
        "only"
            | "each"
            | "equivalent"
            | "terms"
            | "basis"
            | "audited"
            | "unaudited"
            | "restated"
            | "reported"
            | "adjusted"
            | "actual"
            | "actuals"
            | "forecast"
            | "estimated"
            | "estimate"
            | "average"
            | "nominal"
            | "real"
            | "constant"
            | "local"
            | "per"
            | "rate"
            | "change"
            | "variance"
            | "year"
            | "month"
            | "quarter"
            | "margin"
            | "margins"
            | "mix"
            | "increase"
            | "decrease"
    )
}

fn is_break(text: &str) -> bool {
    matches!(text, "" | "(" | ")" | "[" | "]" | "," | ";" | ":" | "-" | "|")
}

/// Whether the scale is in a language that writes a decimal comma: `Mio. €`, `TEUR`.
pub fn continental(text: &str) -> bool {
    let text = tidy(text);
    let continental = header_in_english(&text)
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|word| !word.is_empty() && is_continental(&word.to_lowercase()));
    continental
}

/// Whether `word` is a scale misspelt: "Millon", "Lkhs".
pub fn is_slip(word: &str) -> bool {
    /// One slip away from a scale, and words of their own.
    const NOT_SLIPS: [&str; 22] = [
        "billing", "billings", "billiton", "bullion", "balloon", "balloons", "mission", "missions",
        "minion", "minions", "milling", "milton", "mellon", "pillion", "mullion", "core", "cores",
        "crowe", "chore", "chores", "lake", "lakes",
    ];
    /// Without their vowels.
    const CLIPPED: [&str; 10] =
        ["thsnd", "thnd", "mln", "bln", "trln", "lkh", "lk", "lack", "mn", "bn"];
    const NAMES: [&str; 12] = [
        "thousand",
        "thousands",
        "million",
        "millions",
        "billion",
        "billions",
        "trillion",
        "trillions",
        "crore",
        "crores",
        "lakh",
        "lakhs",
    ];
    let word: Vec<char> = word.to_lowercase().chars().collect();
    let text: String = word.iter().collect();
    if word.len() < 3 || NOT_SLIPS.contains(&text.as_str()) || scale_word(&text).is_some() {
        return false;
    }
    // Each pair of the same letter as one, as Python's re.sub(r"(.)\1", r"\1") does.
    let mut single = String::new();
    let mut i = 0;
    while i < word.len() {
        single.push(word[i]);
        i += if word.get(i + 1) == Some(&word[i]) { 2 } else { 1 };
    }
    if CLIPPED.contains(&single.trim_end_matches('s')) {
        return true;
    }
    NAMES.iter().any(|name| {
        let long = name.len() > 6;
        let same_start = name.starts_with(word[0]);
        // Another first letter, or none, only one slip away: "illions".
        let slips = if long && same_start { 2 } else { 1 };
        (same_start || long)
            && word.len().abs_diff(name.len()) <= slips
            && distance(&word, name) <= slips
    })
}

/// How many letters to add, drop, change or swap with the next one to get `b` from `a`.
fn distance(a: &[char], b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut before: Vec<usize> = Vec::new();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut now = vec![i];
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            let mut cost = (row[j] + 1).min(now[j - 1] + 1).min(row[j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && b[j - 1] == a[i - 2] {
                cost = cost.min(before[j - 2] + 1);
            }
            now.push(cost);
        }
        before = std::mem::replace(&mut row, now);
    }
    row[b.len()]
}

/// The power of ten, and the currencies.
type Unit = (i32, Vec<Currency>);

/// Whether `text` states a scale, or tries to.
fn states(text: &str) -> bool {
    match scan(text, text) {
        Err(_) => true,
        Ok(found) => found.is_some_and(|(places, _)| places > 0),
    }
}

/// The header without what it leaves out, and what that is.
fn exceptions(main: String) -> Result<(String, Vec<String>), Error> {
    static CLAUSES: [Pattern; 3] = [
        Pattern::search(r"[(\[]([^()\[\]]*)[)\]]?"),
        Pattern::search(r"\s-\s([^,;]*)"),
        Pattern::search(r"\b(in\s[^,;)]*)"),
    ];
    let Some((start, end)) = HEADER_EXCEPT.find(&main, 0) else { return Ok((main, Vec::new())) };
    let before = &main[..start];
    let mut after = main[end..].to_string();
    let mut scales: Vec<String> = Vec::new();
    if !states(before) {
        // "Revenue excluding GST (₹ in crore)", "Sales excluding VAT - £m", "excluding GST in ₹
        // crore": the scale comes after what is left out, and is not part of it.
        for clause in &CLAUSES {
            after = clause
                .replace_with(&after, |found| {
                    let inside = found.get(1).unwrap_or("");
                    if !states(inside) {
                        return found.whole().to_string();
                    }
                    scales.push(inside.to_string());
                    " ".to_string()
                })
                .into_owned();
        }
    }
    let (near, beyond) = match after.split_once([')', ';', ':', '|']) {
        Some((near, beyond)) => (near, Some(beyond)),
        None => (after.as_str(), None),
    };
    // "All amounts, except per share data, in ₹ crore": the scale comes after.
    let mut parts = near.split(',');
    let first = parts.next().unwrap_or("");
    let others: Vec<&str> = parts.collect();
    scales.extend(
        others.iter().filter(|p| HEADER_RESUMES.find(**p, 0).is_some()).map(|p| p.to_string()),
    );
    let mut left = vec![first];
    left.extend(others.iter().filter(|p| !scales.iter().any(|s| s == **p)));
    let left_out = left.join(",");
    let left_out = left_out.trim_matches([' ', ',', '.', ':']).to_string();
    let mut new = vec![before.to_string()];
    new.extend(scales.iter().map(|s| format!("( {s} )")));
    new.extend(beyond.map(|part| format!(") {part}")));
    let main = new.join(" ");
    let short = left_out
        .split(',')
        .any(|part| Token { kind: Kind::Word, text: part.trim_matches(is_space) }.is_short());
    if (short || states(&left_out)) && !states(&main) {
        return Err(Error::ambiguous(format!(
            "{} is left out, and has the only scale: write the scale first, as in \"(US$ in \
             millions) excluding tax\"",
            quoted(&left_out)
        )));
    }
    let left_out = if left_out.is_empty() { Vec::new() } else { vec![left_out] };
    Ok((main, left_out))
}

/// The scale and currency `text` states, or None if it states neither.
///
/// It is an error if it states two that disagree, or one that may not be a scale at all, as in
/// `Balance (Cr)`.
///
/// ```
/// use amount_wrangler::detect_scale;
/// let scale = detect_scale("(US$ in millions, except per share data)").unwrap().unwrap();
/// assert_eq!(scale.places, 6);
/// assert_eq!(scale.currency.unwrap().as_str(), "USD");
/// assert_eq!(scale.exceptions, ["per share data"]);
/// ```
pub fn detect_scale(text: &str) -> Result<Option<Scale>, Error> {
    certain(|| read_header(text)).unwrap_or_else(|| {
        gave_up(); // for a caller that has no use for the error
        Err(Error::too_involved(text))
    })
}

fn read_header(text: &str) -> Result<Option<Scale>, Error> {
    static MARK: Pattern = Pattern::search(r"(?<![a-z0-9])'(?=[A-Za-z])");
    static LEAD: Pattern = Pattern::search(r"(?i)^\W*(?:and\s+)?");
    let length = text.chars().count();
    if length > MAX_LENGTH {
        return Err(Error::ambiguous(format!("too long for one header ({length} characters)")));
    }
    let tidied = tidy(text);
    let unknown = HEADER_PLURAL.groups(&tidied, 0).or_else(|| HEADER_POWER.groups(text, 0));
    if let Some(unit) = unknown {
        return Err(Error::ambiguous(format!(
            "{} states a unit that is not understood: {}",
            quoted(text),
            quoted(unit.whole())
        )));
    }
    // £'m is £m; '000 keeps its mark.
    let main = header_in_english(&tidied);
    let main = MARK.replace(&main, "");
    let main = HEADER_ROUND.replace_with(&main, |m| m.whole().replace(',', ""));
    let main = HEADER_ROUND_SPACED.replace_with(&main, |m| {
        let mark = if m.whole().starts_with('0') { "'" } else { "" }; // "R'000 000"
        let digits: String = m.whole().chars().filter(char::is_ascii_digit).collect();
        format!("{mark}{digits}")
    });
    let main = HEADER_MARKERS.replace(&main, " ");
    let mut main = HEADER_UNLESS.replace(&main, " ").into_owned();
    let mut shares = None;
    if let Some((start, end)) = HEADER_SHARES_IN.find(&main, 0) {
        let rest = format!("{}{}", &main[..start], &main[end..]);
        // "Shares in thousands" and nothing else: the column counts shares.
        if states(&rest) {
            shares = Some(LEAD.replace(&main[start..end], "").into_owned());
            main = rest;
        }
    }
    let (main, mut exceptions) = exceptions(main)?;
    exceptions.extend(shares);
    let Some((places, options)) = scan(&main, text)? else { return Ok(None) };
    let (currency, currency_options) = one_or_open(options);
    let places = places as u32;
    Ok(Some(Scale { places, currency, currency_options, exceptions, text: text.into() }))
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let kinds = [
        ("zeros", Kind::Zeros),
        ("times", Kind::Times),
        ("cur", Kind::Currency),
        ("badcur", Kind::BadCurrency),
        ("num", Kind::Number),
        ("word", Kind::Word),
        ("other", Kind::Other),
    ];
    let all = HEADER_TOKEN.all(text);
    all.iter()
        .filter_map(|m| {
            kinds.iter().find_map(|(name, kind)| Some(Token { kind: *kind, text: m.name(name)? }))
        })
        .collect()
}

/// The power of ten and the currencies `main` states, or None if it states neither.
fn scan(main: &str, text: &str) -> Result<Option<Unit>, Error> {
    let tokens = join(split_glued(tokens(main)));
    if let Some(foreign) = HEADER_FOREIGN.groups(main, 0) {
        return Err(not_understood(text, &one_spaced(foreign.whole())));
    }
    let none = Token { kind: Kind::Other, text: "" };
    // The token `i`, or an empty one beyond either end.
    let at = |i: usize| tokens.get(i).copied().unwrap_or(none);
    let before_by = |i: usize, n: usize| i.checked_sub(n).map_or(none, at);
    let money = tokens.iter().any(Token::is_currency);
    let counted = counted_unit(main, text)?;
    let mut places: Vec<(i32, String)> = Vec::new();
    let place = |places: &mut Vec<(i32, String)>, power: i32, word: &str| match places
        .iter_mut()
        .find(|p| p.0 == power)
    {
        Some(known) => known.1 = word.into(),
        None => places.push((power, word.into())),
    };
    let mut options: Vec<Currency> = Vec::new();
    let mut doubtful: Option<String> = None;
    // Set where a unit is stated but not understood. Taking it as "no scale" would be a silent
    // error of the size of the scale.
    let mut unread: Option<String> = None;
    let mut unless_scaled: Option<String> = None;
    // Whether a currency stands anywhere but at an amount: "costs were $950 million" says nothing
    // about the figures below it.
    let mut stated = false;
    let mut i = 0;
    while i < tokens.len() {
        let kind = tokens[i].kind;
        let word = tokens[i].text.trim_end_matches('.');
        let previous = before_by(i, 1);
        let mut found: Vec<Currency> = match kind {
            Kind::Currency | Kind::Word => currency_of(tokens[i].text).to_vec(),
            _ => Vec::new(),
        };
        if kind == Kind::BadCurrency {
            // USD$ says it twice; "IN$" is a word; B$ and others are dollars not known here.
            found = currency_of(&word[..word.len() - 1]).to_vec();
            if found.is_empty() && word == "IN$" {
                found = currency_of("$").to_vec();
            }
            if found.is_empty() {
                unread = Some(word.into());
            }
        }
        if !found.is_empty() {
            if !options.is_empty() {
                options.retain(|c| found.contains(c));
                if options.is_empty() {
                    let text = quoted(text);
                    return Err(Error::ambiguous(format!(
                        "{text} names two currencies: which one applies here?"
                    )));
                }
            } else {
                options = found;
            }
            // "$.01"
            let next = [at(i + 1), at(i + 2)].into_iter().find(|t| t.text != ".").unwrap_or(none);
            let in_amount = previous.kind == Kind::Number
                || next.kind == Kind::Number
                || (is_strong(&previous.word()) && before_by(i, 2).kind == Kind::Number);
            stated |= !in_amount;
            i += 1;
            continue;
        }
        let further = before_by(i, 2);
        if kind == Kind::Word {
            let (step, power, weak) = scale_at(&tokens, i);
            let after = i + step.max(1);
            let following = at(after);
            let before = previous.word();
            let small = word.to_lowercase();
            if previous.kind == Kind::Zeros && weak && word.len() < 3 {
                unread = Some(word.into()); // "£000m" may be thousands or millions
            } else if step == 0 {
                let beside = previous.is_currency()
                    || following.is_currency()
                    || (previous.text == "(" && further.is_currency());
                let alone = is_break(previous.text)
                    && (is_break(following.text)
                        || (following.text == "of" && at(after + 1).is_currency()));
                // Of the scales not read, those that are also a column's name: "Bill ($)".
                let name =
                    matches!(small.as_str(), "bill" | "mill" | "mills" | "man" | "md" | "arab");
                let unsure = is_unsure(&small);
                if is_slip(word) // ₹ Millon
                    || (alone && money && unsure && (i > 0 || !name)) // Revenue ($), mil
                    || (unsure && (beside || before == "in"))
                // $ mil
                {
                    unread = Some(word.into());
                } else if before == "in" && further.is_currency() {
                    if !is_in_full(&small) {
                        unless_scaled = Some(word.into()); // not "Dollars in tables in millions"
                    }
                } else if previous.is_currency()
                    && following.text == ")"
                    && further.text == "("
                    && !is_in_full(&small)
                    && !matches!(small.as_str(), "only" | "net" | "gross" | "each")
                {
                    unread = Some(word.into()); // (₹ Lkhs)
                }
            } else if previous.kind == Kind::Number {
                // "above ₹10 lakh" is an amount; "₹ in 100 crore" is a scale nobody else uses.
                if counted.is_none() && further.text.to_lowercase() == "in" {
                    unread = Some(format!("{} {word}", previous.text));
                }
            } else if before == "per" || (before == "-" && further.kind == Kind::Number) {
                // a rate, or "10-K"
            } else if before == "/" {
                // "₹/million" is a rate, "Rs/Lakhs" a scale, "assets/ million" one that has lost
                // its currency sign. "Dr/Cr" is neither.
                if !weak || further.is_currency() {
                    unread = Some(format!("/{word}"));
                }
            } else if is_count(&before) {
                unread = Some(format!("{before} {word}"));
            } else if before == "of" && is_count(&further.text.to_lowercase()) {
                unread = Some(format!("{} of {word}", further.text));
            } else if [further, previous].iter().any(|t| t.text.to_lowercase() == "nearest") {
                // The figures may be cut to thousands, or written out and only rounded to them.
                doubtful = Some(word.into());
            } else if !weak || previous.is_currency() {
                place(&mut places, power, word);
            } else if following.is_currency() {
                if matches!(word, "T" | "t" | "L" | "l") {
                    unread = Some(word.into());
                } else {
                    place(&mut places, power, word); // k€, M USD
                }
            } else if (!options.is_empty()
                && (matches!(before.as_str(), "in" | "")
                    || (before == "(" && matches!(word.get(..2), Some("Cr" | "cr" | "CR")))))
                || (before == "in" && unit_letter(word).is_none())
            {
                place(&mut places, power, word);
            } else if (money && is_break(previous.text) && is_break(following.text) && word != "B")
                || before == "in"
                || (before == "(" && following.text == ")" && word != "B")
                || tokens.len() == step
            {
                doubtful = Some(word.into()); // Revenue ($) m
            }
            i += step.max(1);
            continue;
        }
        let zeros = word.matches('0').count();
        if kind == Kind::Times {
            if at(i + 1).text == "of" && !at(i + 2).is_currency() {
                doubtful = Some(format!("{} of", word.trim_matches(is_space))); // "1000s of customers ($)"
            } else {
                place(&mut places, zeros as i32, word.trim_matches(is_space));
            }
        } else if kind == Kind::Zeros && zeros > 2 && previous.kind != Kind::Number {
            // A bare 000 may be anything: it counts after a currency or "in", or in brackets.
            let before = previous.text.to_lowercase();
            if word.trim_matches(is_space) != "000"
                || matches!(before.as_str(), "(" | "in" | "omitted")
                || previous.is_currency()
            {
                let bare = format!("'{}", word.trim_matches(is_space).trim_matches(['\'', 's']));
                place(&mut places, zeros as i32, &bare);
            } else if money && previous.kind != Kind::Zeros {
                doubtful = Some(bare_zeros(word)); // "$ (add 000)"
            }
        } else if kind == Kind::Zeros
            && (previous.is_currency() || (money && previous.text.eq_ignore_ascii_case("in")))
        {
            unread = Some(bare_zeros(word)); // "₹ in '00"
        }
        i += 1;
    }

    let words: Vec<&Token> = tokens
        .iter()
        .filter(|t| !matches!(t.text, "(" | ")" | "[" | "]" | ":" | "." | ","))
        .collect();
    if let ([first, second], true, None) = (&words[..], places.is_empty(), counted) {
        let word = second.word();
        if first.is_currency()
            && second.kind == Kind::Word
            && !second.is_currency()
            && !names_money(&word)
            && !(is_no_unit(&word)
                || is_in_full(&word)
                || is_in_unit(&word)
                || is_around_unit(&word))
        {
            unread = Some(word); // "₹ Zillions": a header that is all unit
        }
    }
    if let Some(counted) = counted {
        places = vec![(counted, "the unit".into())];
    }
    if places.is_empty() {
        unread = unread.or(unless_scaled);
    }
    if let Some(unread) = unread {
        return Err(not_understood(text, &unread));
    }
    if places.len() > 1 {
        let all: Vec<_> = places.into_iter().map(|p| p.1).collect();
        return Err(Error::ambiguous(format!(
            "{} states more than one scale ({})",
            quoted(text),
            all.join(", ")
        )));
    }
    if let (Some(doubtful), true) = (doubtful, places.is_empty()) {
        return Err(Error::ambiguous(format!(
            "{} in {} may not be the scale of the figures: if it is, pass it as a full word, such \
             as \"crore\"",
            quoted(&doubtful),
            quoted(text)
        )));
    }
    if places.is_empty() && (options.is_empty() || !stated) {
        return Ok(None);
    }
    Ok(Some((places.first().map_or(0, |p| p.0), options)))
}

fn bare_zeros(word: &str) -> String {
    word.trim_matches(is_space).into()
}

fn not_understood(text: &str, unit: &str) -> Error {
    // The unit may have been put into other words by now: then the header has to do.
    let part = if text.contains(unit) { format!(": {}", quoted(unit)) } else { String::new() };
    Error::ambiguous(format!("{} states a unit that is not understood{part}", quoted(text)))
}

/// The power of ten of a unit that is a number: 8 for "in 100 million yen".
///
/// Without "in" or "unit", as in "(100 million yen)" or "RMB 10,000", it may be the unit or an
/// amount, so it is an error.
fn counted_unit(main: &str, text: &str) -> Result<Option<i32>, Error> {
    static APART: Pattern = Pattern::search(r"[()\[\];|]|\s-\s");
    if !main.contains('1') {
        return Ok(None);
    }
    let mut after_money = false;
    for clause in APART.replace(main, "\0").split('\0') {
        let tokens = tokens(clause);
        let beside = after_money && tokens.len() == 1; // "US$ (1,000)"
        if !tokens.is_empty() {
            after_money = tokens.last().is_some_and(Token::is_currency);
        }
        let mut numbers = Vec::new();
        let mut words = Vec::new();
        let mut money = false;
        for token in &tokens {
            let word = token.text.trim_matches(['\'', '.', ' ']);
            let currency = !currency_of(word).is_empty();
            money |= currency;
            match token.kind {
                Kind::Number => numbers.push(word),
                Kind::Word if !currency => words.push(word.to_lowercase()),
                _ => {}
            }
        }
        // The scales of "in 100 million yen" and "$1m".
        let power = |word: &str| match word {
            "m" | "mm" => Some(6),
            "b" => Some(9),
            _ => scale_word(word),
        };
        let scales: Vec<i32> = words.iter().filter_map(|w| power(w)).collect();
        let others =
            words.iter().any(|w| power(w).is_none() && !is_in_unit(w) && !is_around_unit(w));
        let ([number], true, false, true) =
            (&numbers[..], scales.len() < 2, others, money || beside)
        else {
            continue;
        };
        let number: String = number.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        let places = number.matches('0').count() as i32 + scales.first().unwrap_or(&0);
        let round = number.strip_prefix('1').is_some_and(|rest| rest.bytes().all(|b| b == b'0'));
        if !round || places < if beside { 2 } else { 3 } {
            continue; // "(US$ 22 billion)" is an amount: units are powers of ten
        }
        if words.iter().any(|w| is_in_unit(w)) {
            return Ok(Some(places));
        }
        return Err(Error::ambiguous(format!(
            "{} in {} may be the unit of the figures or an amount: if it is the unit, write \"in\" \
             before it, as in \"in 100 million yen\"",
            quoted(clause.trim()),
            quoted(text)
        )));
    }
    Ok(None)
}

/// Without what stands between a currency and a short scale: "$-m", "$ (m)", "m of $".
fn join(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for (i, token) in tokens.iter().enumerate() {
        if let (Some(last), Some(after)) = (out.last(), tokens.get(i + 1)) {
            let between = matches!(token.text, "-" | "," | "." | ":" | "'");
            let opens = token.text == "(" && tokens.get(i + 2).is_some_and(|t| t.text == ")");
            if (between || opens) && last.is_currency() && after.is_short() {
                continue;
            }
            if token.text.eq_ignore_ascii_case("of") && last.is_short() && after.is_currency() {
                continue;
            }
        }
        out.push(*token);
    }
    out
}

/// `USDm` is a code and a scale.
fn split_glued(tokens: Vec<Token>) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let is_known = |code: &str| code.as_bytes().try_into().is_ok_and(is_code);
    for token in tokens {
        let word = token.text.trim_end_matches('.');
        let mut cut = None;
        if token.kind == Kind::Word && word.len() > 3 {
            let (start, scale) = word.split_at(3);
            let (short, end) = word.split_at(word.len() - 3);
            if is_known(start)
                && !token.is_currency()
                && (scale_word(&scale.to_lowercase()).is_some()
                    || scale_letter(scale).is_some()
                    || unit_letter(scale).is_some())
            {
                cut = Some((start, scale));
            } else if is_known(end)
                && matches!(short, "k" | "K" | "m" | "M" | "T" | "t" | "bn" | "Mn" | "mn")
            {
                cut = Some((short, end)); // mUSD, TEUR
            }
        }
        match cut {
            Some((a, b)) => out.extend([a, b].map(|text| Token { kind: Kind::Word, text })),
            None => out.push(token),
        }
    }
    out
}

/// Tokens used, power of ten, and whether it needs a currency beside it to count.
fn scale_at(tokens: &[Token], i: usize) -> (usize, i32, bool) {
    let word = tokens[i].text.trim_end_matches('.');
    let small = word.to_lowercase();
    if stacks(&small).is_some() || matches!(word, "L" | "l") {
        let next = |n: usize| tokens.get(i + n).map(|t| t.text.trim_end_matches('.'));
        let of = next(1) == Some("of");
        let joined = if of { next(2) } else { next(1) };
        if let Some(both) = joined.and_then(|second| stacked(word, second)) {
            return (if of { 3 } else { 2 }, both, false);
        }
    }
    match small.as_str() {
        "hundreds" => return (1, 2, false),
        "hundred" => return (1, 2, true),
        _ => {}
    }
    if let Some(power) = scale_word(&small) {
        return (1, power, !is_strong(&small));
    }
    match scale_letter(word).or(unit_letter(word).map(|u| u.0)) {
        Some(power) => (1, power, true),
        None => (0, 0, false),
    }
}
