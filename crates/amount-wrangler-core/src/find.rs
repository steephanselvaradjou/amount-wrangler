//! The amounts inside a longer text, and where each one is.
//!
//! A pattern finds the numbers. From each number the words around it are taken in for as long as
//! they belong to an amount, and the piece is then read as a single amount is, so that a text and
//! a single amount cannot be read in two ways. What was taken in and cannot be read is reported,
//! not dropped.

use std::cmp::Ordering;

use crate::decimal::Decimal;
use crate::error::Error;
use crate::header::is_slip;
use crate::note::{Note, NoteCode};
use crate::parse::{Diagnostic, Reader, Status};
use crate::pattern::{certain, next_char, Groups, Hay, Pattern};
use crate::patterns::*;
use crate::text::{ahead, back, is_letter, is_space, is_word, one_spaced, quoted};
use crate::types::{Amount, Basis, Scale};
use crate::vocab::{currency_of, is_unsure, scale_letter, scale_word, unit_letter, MARKS};

/// One amount in a text.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Found {
    /// How it was written: `text[start..end]`, in bytes.
    pub text: String,
    pub start: usize,
    pub end: usize,
    /// The amount, or why it has none.
    pub reading: Diagnostic,
    /// The word that makes it a limit, as in "over 5 million". The amount is that limit.
    pub limit: String,
}

impl Found {
    pub fn amount(&self) -> Option<&Amount> {
        self.reading.amount.as_ref()
    }
}

/// A number and what belongs to it, by its place in the text.
#[derive(Debug, Clone, Default)]
struct Piece {
    start: usize,
    end: usize,
    digits: String,
    /// Whether a currency, a scale and a percent sign were written with it.
    before: bool,
    after: bool,
    scale: bool,
    percent: bool,
    /// Whether the scale stands before the number, as in "TEUR 478".
    leads: bool,
    /// A lone letter for a scale, and whether a space stands before it.
    letter: String,
    apart: bool,
    /// Whether it is a range, and whether that has no scale at either end.
    ranged: bool,
    bare: bool,
    /// The scale at the end of the list it is in, and the number that has it.
    listed: String,
    last: String,
    /// Whether a dash stands before it that belongs to the sentence.
    dashed: bool,
}

impl Piece {
    fn counts(&self) -> bool {
        self.before || self.after || self.scale || self.percent
    }
}

/// Every amount in `text`, in order: its place, and what it says or why that is unclear.
///
/// An amount is a number with a currency, a scale or a percent sign. A plain number is none, and
/// neither is a date, a period or part of a code.
///
/// Words that change what is said stay outside the amount, and are reported with it: `about`
/// makes it approximate, `net` or `gross` right beside it sets its basis, `over` sets `limit` and
/// adds a note, and `per share` adds one. Brackets around an amount do not make it negative, as
/// they do in a table. Amounts written in words, such as `five million`, are found and refused.
/// "From $5 to $7 million" is a range, and "from $5 million to $7 million" gives two amounts,
/// since it may be a change.
///
/// ```
/// use amount_wrangler::find_amounts;
/// let found = find_amounts("Sales rose 12.4% to US$4.2 billion in 2025.");
/// let texts: Vec<&str> = found.iter().map(|f| f.text.as_str()).collect();
/// assert_eq!(texts, ["12.4%", "US$4.2 billion"]);
/// assert_eq!(found[1].amount().unwrap().low.to_string(), "4200000000");
/// ```
pub fn find_amounts(text: &str) -> Vec<Found> {
    // Only a header can be wrong, and there is none here.
    Reader::new().find_amounts(text).unwrap_or_default()
}

impl Reader {
    /// [`find_amounts`] with what is known about the text.
    ///
    /// The header is the unit of a text that states it once, as in "(dollars in millions)", and
    /// then writes `$510`. It goes to amounts with a currency and no scale of their own, with a
    /// note. One that is about a single share, has cents or is written out in full is left as it
    /// stands, with a note, and one that may be either is unclear. Plain numbers are never
    /// scaled. A currency in the header is the default one, unless that is given. Without a
    /// header, a text that says "in millions" itself gets a note on each such amount, which is
    /// read as it stands.
    pub fn find_amounts(&self, text: &str) -> Result<Vec<Found>, Error> {
        self.find(text, false)
    }

    /// Plain numbers too, the numbers of dates among them.
    pub fn find_numbers(&self, text: &str) -> Result<Vec<Found>, Error> {
        self.find(text, true)
    }

    fn find(&self, text: &str, plain: bool) -> Result<Vec<Found>, Error> {
        certain(|| self.search(text, plain)).unwrap_or_else(|| {
            // Something may be missing, so the text as a whole is not taken for searched.
            let reason = "the text is too involved to be searched with certainty: pass it in parts";
            Ok(vec![refused(text, 0, text.len(), reason)])
        })
    }

    fn search(&self, text: &str, plain: bool) -> Result<Vec<Found>, Error> {
        let (reader, unit) = self.for_text()?;
        let text = Hay::from(text);
        let mut pieces = pieces(text, plain);
        share(text, &mut pieces);
        for (piece, _) in &mut pieces {
            leave_dash(&text, piece);
        }
        let said = if unit.is_none() { everywhere(&FIND_STATED, text).next() } else { None };
        let stated = said.map_or(String::new(), |(start, end)| one_spaced(&text[start..end]));
        let search = Search { text, reader, unit, stated };
        let losses = losses(text, &pieces);
        let mut found: Vec<Found> = Vec::with_capacity(pieces.len());
        for ((piece, lead), loss) in pieces.iter().zip(&losses) {
            found.push(search.read(piece, lead, loss));
        }
        let amounts = found.len();
        let mut next = 0;
        for (start, end) in everywhere(&FIND_IN_WORDS, text) {
            while next < amounts && found[next].end <= start {
                next += 1;
            }
            if next < amounts && found[next].start < end {
                continue;
            }
            let reason = "amounts in words are not read: write it in digits, as in \"5 million\"";
            found.push(refused(&text, start, end, reason));
        }
        found.sort_by_key(|f| f.start);
        Ok(found)
    }
}

fn refused(text: &str, start: usize, end: usize, reason: &str) -> Found {
    let text = text[start..end].to_string();
    let reading = Diagnostic::refused(&text, reason.into());
    Found { text, start, end, reading, limit: String::new() }
}

/// Every match in a text of any length. One search through a long text would run into the limit
/// on the steps that a pattern may take, so this looks at one part after the other.
fn everywhere<'t>(
    pattern: &'static Pattern,
    text: Hay<'t>,
) -> impl Iterator<Item = (usize, usize)> + 't {
    /// How far a match may begin into a part, what is seen beyond that, and what before it.
    const PART: usize = 4_000;
    const BEYOND: usize = 1_000;
    const BEFORE: usize = 10;
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < text.len() {
            let from = back(&text, at, BEFORE, 0);
            let last = ahead(&text, at, PART);
            let part = text.part(from, ahead(&text, last, BEYOND));
            match pattern.find(part, at - from) {
                Some((start, end)) if from + start < last || last == text.len() => {
                    at = from + end;
                    return Some((from + start, from + end));
                }
                _ => at = last,
            }
        }
        None
    })
}

/// Each amount, with a word before it that is needed to read it.
fn pieces(text: Hay, plain: bool) -> Vec<(Piece, &'static str)> {
    let mut out = Vec::new();
    let mut held: Option<Piece> = None;
    let mut at = 0;
    while let Some(mut piece) = held.take().or_else(|| next(text, at, None)) {
        at = piece.end;
        let lead = FIND_BETWEEN.groups(text.part(0, piece.start), back(&text, piece.start, 12, 0));
        let word = lead.and_then(|l| l.get(1)).unwrap_or("").to_lowercase();
        if let Some(join) = FIND_JOIN.groups(text, piece.end) {
            let second = next(text, join.end(), Some(join.end()));
            if let Some(second) = &second {
                if is_range(&piece, second, &join, &word) {
                    piece.ranged = true;
                    piece.bare = !(piece.scale || second.scale);
                    piece.end = second.end;
                    piece.scale = true;
                    at = piece.end;
                    out.push((piece, if join.get(2) == Some("and") { "between " } else { "" }));
                    continue;
                }
            }
            held = second;
        }
        if piece.counts() || plain {
            out.push((piece, ""));
        }
    }
    out
}

/// Give "$381" and "$356" the scale at the end of "$381, $356 and $301 million".
fn share(text: Hay, pieces: &mut [(Piece, &'static str)]) {
    for i in (1..pieces.len()).rev() {
        let last = &pieces[i].0;
        if !(last.before && last.scale) || last.ranged || last.percent {
            continue;
        }
        let written = &text[last.start..last.end];
        let after = written.rfind(&last.digits).map_or(0, |at| at + last.digits.len());
        let scale = written[after..].trim_matches([')', ' ']).to_string();
        let digits = last.digits.clone();
        let mut between = &FIND_LAST;
        for j in (0..i).rev() {
            let next = pieces[j + 1].0.start;
            let one = &mut pieces[j].0;
            if !one.before
                || one.after
                || one.scale
                || one.percent
                || next < one.end
                || !between.is_match(text.part(one.end, next))
            {
                break;
            }
            one.listed = scale.clone();
            one.last = digits.clone();
            between = &FIND_LISTED;
        }
    }
}

/// Leave out a dash that belongs to the sentence: "Revenue - €5 million" is no loss. A minus stands
/// right before its amount, or alone with it on its line.
fn leave_dash(text: &str, piece: &mut Piece) {
    let written = &text[piece.start..piece.end];
    let Some(rest) = written.strip_prefix(['-', '–']) else { return };
    let amount = rest.trim_start_matches(is_space);
    if amount.len() == rest.len() {
        return;
    }
    let on_line = |c: &char| *c != '\n';
    let mut before = text[..piece.start].chars().rev().take_while(on_line);
    let in_sentence = match before.find(|c| !is_space(*c)) {
        Some(last) => is_word(last) || matches!(last, ')' | ']' | '"' | '”' | '’' | '\'' | '%'),
        None => text[piece.end..].chars().take_while(on_line).any(is_letter), // "- €5 million in fees", one line of a list
    };
    if in_sentence {
        piece.start = piece.end - amount.len();
        piece.dashed = true;
    }
}

fn is_range(first: &Piece, second: &Piece, join: &Groups, word: &str) -> bool {
    if first.counts() && first.percent != second.percent {
        return false;
    }
    if second.before && !first.before {
        return false; // "Item 5 - $10 million"
    }
    let by = join.get(2).unwrap_or("");
    let spaced = |group: usize| join.get(group).is_some_and(|s| !s.is_empty());
    let is_year = |piece: &Piece| FIND_YEAR.is_match(&piece.digits);
    if !second.counts() {
        // "$1,500-2,500", and not "$5 million - 10 customers"
        return first.before
            && (first.leads || !first.scale)
            && matches!(by, "-" | "–" | "—")
            && !is_year(second);
    }
    if by == "and" {
        return word == "between";
    }
    if (spaced(1) || spaced(3)) && !first.counts() && is_year(first) {
        return false; // "in 2024 - 5 million"
    }
    if by == "to" {
        // "rose $2 million to $5 million" gives two amounts, "$2 to $5 million" is one range.
        return !(first.scale || first.percent) && (second.scale || second.percent);
    }
    spaced(1) == spaced(3)
}

/// Where the next number starts and ends: `1,234.5`, `.5` or `1 234 567,89`.
fn number_from(text: &str, at: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    // The dot of "c.5%" is that of the word.
    let of_word = |i: usize| i > 0 && is_circa(&text[..=i]);
    let start = (at..bytes.len())
        .find(|&i| digit(i) || (bytes[i] == b'.' && digit(i + 1) && !of_word(i)))?;
    if let Some(end) = spaced_number(text, start) {
        return Some((start, end));
    }
    let more = bytes[start + 1..].iter().position(|b| !matches!(b, b'0'..=b'9' | b'.' | b','));
    Some((start, more.map_or(bytes.len(), |n| start + 1 + n)))
}

/// Whether `text` ends in "c.", "ca." or "approx.".
fn is_circa(text: &str) -> bool {
    let Some(text) = text.strip_suffix('.') else { return false };
    ["c", "ca", "approx"]
        .iter()
        .any(|word| text.strip_suffix(word).is_some_and(|before| !before.ends_with(is_word)))
}

/// Where a number ends whose groups of three stand apart, as in `1 234 567`.
fn spaced_number(text: &str, start: usize) -> Option<usize> {
    let rest = &text[start..];
    let first = rest.bytes().take_while(u8::is_ascii_digit).count();
    let gap = rest[first..].chars().next()?;
    if !(1..=3).contains(&first)
        || rest.starts_with('0')
        || !matches!(gap, ' ' | '\'' | '’' | '\u{a0}' | '\u{202f}' | '\u{2009}')
    {
        return None;
    }
    // "in 2025/26 235.5 million" holds two numbers
    let mut before = text[..start].chars().rev();
    if matches!(before.next(), Some('-' | '–' | '—' | '/' | '|')) {
        let year: Vec<char> = before.take(4).collect();
        if let [d, c, b, a] = year[..] {
            if matches!((a, b), ('1', '9') | ('2', '0')) && c.is_ascii_digit() && d.is_ascii_digit()
            {
                return None;
            }
        }
    }
    let mut end = first;
    while let Some(group) = rest[end..].strip_prefix(gap) {
        let group = group.as_bytes();
        let digits = group.iter().take_while(|b| b.is_ascii_digit()).count();
        // "a $800 364-day loan" holds two numbers
        let name = group.get(3) == Some(&b'-') && group.get(4).is_some_and(u8::is_ascii_alphabetic);
        if digits != 3 || name {
            break;
        }
        end += gap.len_utf8() + 3;
    }
    if end == first {
        return None;
    }
    if let Some(fraction) = rest[end..].strip_prefix(['.', ',']) {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            end += 1 + digits;
        }
    }
    Some(start + end)
}

/// Where the word or sign after a number starts and ends, over a gap of six spaces at most and one
/// line break in their middle: `million`, `Mio.`, `€`, `%`, the `/-` of `500/-` and the `d'` of `d'euros`.
fn word_from(text: &str, at: usize) -> Option<(usize, usize)> {
    let start = after_gap(text, at);
    let rest = &text[start..];
    let first = rest.chars().next()?;
    let second = rest[first.len_utf8()..].chars().next();
    if matches!((first, second), ('d' | 'D', Some('\'' | '’'))) {
        let end = 1 + second.map_or(0, char::len_utf8);
        if rest[end..].starts_with(is_word) {
            return Some((start, start + end));
        }
    }
    if let Some(end) = dollars_at(rest) {
        return Some((start, start + end));
    }
    if is_letter(first) {
        let end = rest.find(|c| !is_letter(c)).unwrap_or(rest.len());
        return Some((start, start + end + usize::from(rest[end..].starts_with('.'))));
    }
    if first == '/' && matches!(second, Some('-' | '=')) {
        return Some((start, start + 2));
    }
    (first == '%' || MARKS.contains(first)).then(|| (start, start + first.len_utf8()))
}

/// Where the dollars end that `text` starts with: `US$`, `HK$`, and `TT$` too, which is refused.
fn dollars_at(text: &str) -> Option<usize> {
    // No further than that: the text may be long, and this is asked at each of its numbers.
    let end = text.bytes().take(5).position(|b| b == b'$')?;
    let country = &text.as_bytes()[..end];
    (end > 0 && country[0].is_ascii_uppercase() && country.iter().all(u8::is_ascii_alphabetic))
        .then_some(end + 1)
}

fn after_gap(text: &str, at: usize) -> usize {
    let spaces = |at: usize| {
        let gap = text[at..].chars().take(3).take_while(|c| is_space(*c) && *c != '\n');
        at + gap.map(char::len_utf8).sum::<usize>()
    };
    let at = spaces(at);
    spaces(at + usize::from(text[at..].starts_with('\n')))
}

/// Whether a scale follows that is English, though French spells it the same: "millions de".
fn is_plain_scale(text: &str, at: usize) -> bool {
    let start = after_gap(text, at);
    let rest = &text[start..];
    let end = rest.find(|c| !is_letter(c)).unwrap_or(rest.len());
    let word = &rest[..end];
    let scales = ["million", "millions", "billion", "billions"];
    scales.iter().any(|s| s.eq_ignore_ascii_case(word))
        && !rest[end..].trim_start_matches(is_space).starts_with(['d', 'D'])
}

/// Where the sign starts that `text` ends with, perhaps with a space after it.
fn sign_at_end(text: &str, signs: &[char]) -> Option<usize> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let bare = text.strip_suffix(|c| is_space(c) && c != '\n').unwrap_or(text);
    let sign = bare.chars().next_back().filter(|c| signs.contains(c))?;
    Some(bare.len() - sign.len_utf8())
}

/// The sign before an amount that starts at `start`: `-` and `+` only after a space or a bracket.
fn sign_before(text: &str, start: usize, floor: usize) -> Option<usize> {
    let signs = ['-', '−', '–', '+', '~', '≈', '∼'];
    let from = back(text, start, 3, floor);
    let at = from + sign_at_end(&text[from..start], &signs)?;
    let about = text[at..].starts_with(['~', '≈', '∼']);
    let free = |c: char| is_space(c) || matches!(c, '(' | '[' | ':' | '=');
    (about || at == 0 || text[..at].ends_with(free)).then_some(at)
}

/// The sign of "€ -640k" and "₹~5 Cr".
const INSIDE: [char; 5] = ['-', '−', '–', '~', '≈'];

/// The first amount or plain number from `at` on. `only`: it has to start there.
fn next(text: Hay, at: usize, only: Option<usize>) -> Option<Piece> {
    let mut place = at;
    loop {
        let (number, number_end) = number_from(&text, place)?;
        if only.is_some_and(|only| number > ahead(&text, only, 8)) {
            return None;
        }
        place = number_end;
        let all = &text[number..number_end];
        let written = all.trim_end_matches(['.', ',']);
        let mut end = number + written.len();
        let whole = written.len() == all.len();
        let digits = written.to_string();
        if let Some((start, end)) = unit_before(text, number, end, at) {
            if only.is_none_or(|only| only == start) {
                let mut piece = Piece {
                    start,
                    end,
                    digits,
                    before: true,
                    scale: true,
                    leads: true,
                    ..Piece::default()
                };
                if whole {
                    after(text, &mut piece);
                }
                return Some(piece);
            }
        }
        let (start, mut money) = before(text, number, at);
        let Some(mut start) = start.filter(|s| only.is_none_or(|only| only == *s)) else {
            if only.is_some() {
                return None;
            }
            // The rest of "A2500K" is the same code.
            place += text[place..].find(|c| !is_word(c)).unwrap_or(text.len() - place);
            continue;
        };
        if start > at && text[..start].ends_with('(') && text[end..].starts_with(')') {
            // "$(5.2) million" and "($5.2) million", where the brackets say it is negative.
            let (opened, outer) = before(text, start - 1, at);
            let word = word_from(&text, end + 1).map_or("", |(start, end)| &text[start..end]);
            let word = word.trim_end_matches('.').to_lowercase();
            if let Some(opened) = opened {
                if !(outer && money) && (outer || (word.len() > 1 && scale_word(&word).is_some())) {
                    start = opened;
                    end += 1;
                    money |= outer;
                }
            }
        }
        let mut piece = Piece { start, end, digits, before: money, ..Piece::default() };
        if whole || end > number_end {
            after(text, &mut piece);
        }
        return Some(piece);
    }
}

/// Where an amount such as "TEUR 478" or "Mio. EUR (5)" starts and ends, if this is one.
fn unit_before(text: Hay, at: usize, end: usize, floor: usize) -> Option<(usize, usize)> {
    if at > floor && text[..at].ends_with('(') && text[end..].starts_with(')') {
        if let Some((start, _)) = unit_before(text, at - 1, end, floor) {
            return Some((start, end + 1));
        }
    }
    let from = back(&text, at, 24, floor);
    let mut window = text.part(from, at);
    if let Some(sign) = sign_at_end(&window, &INSIDE) {
        window = window.part(0, sign);
    }
    let bare = window.trim_end_matches(is_space);
    let money = bare.ends_with(['$', '€', '£', '₹', '¥']);
    let named = window.trim_end_matches(|c: char| c == '.' || is_space(c));
    if !money && !named.ends_with(is_letter) {
        return None;
    }
    let start = from + FIND_UNIT_BEFORE.find(window, 0)?.0;
    if start > floor && text[..start].ends_with(is_alphanumeric) {
        return None; // the window begins inside a word
    }
    Some((sign_before(&text, start, floor).unwrap_or(start), end))
}

/// Where the amount starts, and whether a currency is before it. None: part of a code.
fn before(text: Hay, at: usize, floor: usize) -> (Option<usize>, bool) {
    let from = back(&text, at, 12, floor);
    let (mut start, mut money) = (at, false);
    let mut window = text.part(from, at);
    if let Some(sign) = sign_at_end(&window, &INSIDE) {
        if mark_before(window.part(0, sign), &text[at..ahead(&text, at, 1)]).is_some() {
            window = window.part(0, sign);
            start = from + sign;
        }
    }
    for _ in 0..2 {
        // "USD $5"
        let Some(mark) = mark_before(window, &text[at..ahead(&text, at, 40)]) else { break };
        money = true;
        start = from + mark;
        window = window.part(0, mark);
    }
    let of_code = |text: &str| text.ends_with(is_word);
    // "c£5m"
    let circa = money && text[..start].strip_suffix('c').is_some_and(|text| !of_code(text));
    if start > floor && of_code(&text[..start]) && !circa {
        return (None, false);
    }
    if !money && !is_circa(&text[..start]) {
        let mut last = text[floor..start].chars().rev();
        let joined = match last.next() {
            Some('-' | '/' | '.') => last.next().is_some_and(is_word),
            Some(':') => last.next().is_some_and(|c| c.is_ascii_digit()),
            _ => false,
        };
        if joined {
            return (None, false);
        }
    }
    if start > floor {
        if let Some(sign) = sign_before(&text, start, floor) {
            start = sign;
        }
    }
    (Some(start), money)
}

/// Where a currency starts and ends after which come three spaces at most. The pattern says so;
/// this settles by itself what most texts have.
fn currency_at_end(window: Hay) -> Option<(usize, usize)> {
    let bare = window.trim_end_matches(is_space);
    let last = bare.chars().next_back()?;
    let start = bare.len() - last.len_utf8();
    if window.len() - bare.len() <= 1 && !window.ends_with('\n') {
        if MARKS.contains(last) {
            let mut before = bare[..start].chars().rev();
            let near = before.next();
            let near = if near.is_some_and(is_space) { before.next() } else { near };
            // Not "US$", "U.S. $" and "T€".
            if !near.is_some_and(|c| c.is_ascii_alphabetic() || c == '.') {
                return Some((start, window.len()));
            }
        } else if last.is_ascii_lowercase() {
            let word = &bare[bare
                .rfind(|c: char| !c.is_ascii_alphabetic())
                .map_or(0, |i| i + bare[i..].chars().next().map_or(1, char::len_utf8))..];
            let known = [
                "Rs", "rs", "kr", "Kr", "Rp", "KSh", "Ksh", "usd", "inr", "eur", "gbp", "euro",
                "Euro",
            ];
            if !known.contains(&word) {
                return None;
            }
        } else if !(last.is_alphabetic() || last == '.') {
            return None;
        }
    }
    FIND_BEFORE.find(window, 0)
}

/// Where the currency starts that `window` ends with.
fn mark_before(window: Hay, number: &str) -> Option<usize> {
    let (start, end) = currency_at_end(window)?;
    let mark = &window[start..end];
    let name: String = mark.chars().filter(|c| !is_space(*c) && *c != '.').collect();
    if matches!(name.as_str(), "Euro" | "euro") && FIND_EURO.find(number, 0).is_none() {
        return None;
    }
    // "TUSD 5" may be thousands or trillions: reading it refuses it.
    let glued = name.len() == 4
        && name.starts_with(['T', 'B'])
        && name.bytes().all(|b| b.is_ascii_uppercase())
        && !currency_of(&name[1..]).is_empty();
    // "TT$5" is money too, though of a country that is not known here.
    if glued || !currency_of(&name).is_empty() || dollars_at(&name) == Some(name.len()) {
        return Some(start);
    }
    // "R12 500" is in rand, "R2" the second row.
    let row = format!("{}{number}", mark.trim_start_matches(is_space));
    FIND_RAND.find(&row, 0).map(|_| start)
}

fn is_alphanumeric(c: char) -> bool {
    is_word(c) && c != '_'
}

fn is_scale(word: &str) -> bool {
    scale_word(&word.to_lowercase()).is_some()
        || scale_letter(word).is_some()
        || unit_letter(word).is_some()
}

fn exponent(word: &str) -> i32 {
    let letter = if matches!(word, "L" | "l") { 5 } else { 0 };
    scale_word(&word.to_lowercase()).unwrap_or(letter)
}

/// A currency after a number. Codes in small letters are often words: "cad", "try".
fn is_money(word: &str) -> bool {
    let capitals = !word.contains(char::is_lowercase) && word.contains(char::is_uppercase);
    !currency_of(word).is_empty()
        && (capitals
            || !word.is_ascii()
            || word.len() != 3
            || matches!(word, "usd" | "eur" | "gbp" | "inr" | "yen"))
}

/// Money that is not known, or not under this name: "5 million pounds" may be weight.
fn is_unread(word: &str) -> bool {
    matches!(
        word,
        "pound"
            | "pounds"
            | "peso"
            | "pesos"
            | "franc"
            | "francs"
            | "lira"
            | "liras"
            | "dirham"
            | "dirhams"
            | "riyal"
            | "riyals"
            | "shekel"
            | "shekels"
            | "taka"
            | "crowns"
    )
}

/// Units that come with no scale: reported, since they are not known either.
fn is_small(word: &str) -> bool {
    matches!(word, "cents" | "pence" | "paise" | "percentage")
}

/// Take in the scale, percent sign and currency after the number.
fn after(text: Hay, piece: &mut Piece) {
    let mut end = piece.end;
    let mut scales = 0;
    let dated =
        !piece.before && (FIND_YEAR.is_match(&piece.digits) || FIND_DATE.is_match(&piece.digits));
    if (dated || piece.leads) && FIND_UNIT_NEXT.find(text, end).is_some() {
        return; // "2025 TEUR 450", "TEUR 478 TEUR 5"
    }
    if let Some((_, end)) = FIND_HYPHENED.find(text, end) {
        (piece.end, piece.scale) = (end, true); // "a US$5-million deal"
        return;
    }
    for _ in 0..8 {
        if let Some((_, end)) = FIND_NAMED_AFTER.find(text, end) {
            (piece.end, piece.after) = (end, true);
            return;
        }
        if scales == 0 && !is_plain_scale(&text, end) {
            if let Some((_, end)) = FIND_FOREIGN.find(text, end) {
                (piece.end, piece.scale) = (end, true);
                return;
            }
        }
        let Some((name_start, word_end)) = word_from(&text, end) else { return };
        let name = &text[name_start..word_end];
        let bare = name.trim_end_matches('.');
        let bare_end = name_start + bare.len();
        let low = bare.to_lowercase();
        let glued = name_start == end;
        let follows = &text[word_end..ahead(&text, word_end, 2)];
        let next_is = |test: fn(char) -> bool| follows.chars().next().is_some_and(test);
        if matches!(name, "/-" | "/=") {
            piece.end = word_end;
            return;
        }
        if name == "%" || matches!(low.as_str(), "percent" | "pct" | "bps" | "bp") {
            if !piece.scale {
                // "₹12%" is refused
                (piece.end, piece.percent) = (bare_end, true);
            }
            return;
        }
        if matches!(low.as_str(), "per" | "basis") {
            if let (Some((_, end)), false) =
                (FIND_TWO_WORDS.find(text, end), piece.scale || piece.before)
            {
                (piece.end, piece.percent) = (end, true);
            }
            return;
        }
        let long = bare.chars().count() > 1;
        let letter = !long || bare == "MM";
        // "$5 million.The", "$5 million2": a sentence ends there, or a footnote follows.
        let ended = long && (name.ends_with('.') || (is_scale(bare) && next_is(char::is_numeric)));
        if next_is(is_alphanumeric) && !ended {
            if glued && piece.before {
                piece.end = word_end + follows.len(); // "$5m2"
            }
            return; // "Rule 10b5-1", "20 M66 miners"
        }
        // "5 T-shirts", "5 M&M's"
        let part_of_word = || {
            let mut next = follows.chars();
            matches!(next.next(), Some('-' | '&' | '\'' | '’'))
                && next.next().is_some_and(is_letter)
        };
        if is_scale(bare) && scales < 2 && !(letter && (part_of_word() || (scales > 0 && !glued))) {
            if letter {
                piece.letter = bare.into();
                piece.apart = !glued;
            }
            scales += 1;
            piece.scale = true;
            piece.end = bare_end;
            end = bare_end;
            // "Mio. €": the full stop belongs to it if the amount goes on.
            let after = word_from(&text, word_end).map(|(start, end)| &text[start..end]);
            if name.ends_with('.') && after.is_some() {
                end += 1;
            }
            let money = after.is_some_and(|a| is_money(a.trim_end_matches('.')));
            if ended && next_is(is_alphanumeric) && !money {
                return;
            }
            let mut size = exponent(bare);
            while let Some(part) = FIND_PART.groups(text, end) {
                let own = exponent(part.get(1).unwrap_or(""));
                if own >= size {
                    break;
                }
                size = own;
                end = part.end();
                piece.end = end;
            }
            continue;
        }
        let dollars = bare.len() > 1 && bare.ends_with('$');
        if is_money(bare) || dollars || matches!(bare, "€" | "$") {
            let sign = !bare.chars().all(char::is_alphabetic) && piece.before;
            let next = if dollars { leads_next(text, word_end) } else { None };
            if !sign && !next.unwrap_or_else(|| belongs_to_next(text, word_end, piece)) {
                (piece.end, piece.after) = (bare_end, true);
            }
            return;
        }
        let slip = is_slip(bare);
        let mut doubtful = is_unsure(&low)
            || matches!(low.as_str(), "mi" | "dr" | "debit")
            || slip
            || is_unread(&low)
            || is_small(&low)
            || FIND_RUN_ON.find(bare, 0).is_some();
        if !(is_small(&low) || matches!(low.as_str(), "mil" | "bil" | "tril") || slip) {
            doubtful &= piece.counts();
        }
        if doubtful || (glued && piece.before) {
            // "$5 mil", "5 million pounds" and "$5x": without the word, the amount would be wrong.
            (piece.end, piece.scale) = (bare_end, true);
        }
        return;
    }
}

/// Whether "US$" and the like, which end here, stand before a number of their own: always, but for a
/// year, as in "5 million US$ 2024". None if no number follows.
fn leads_next(text: Hay, at: usize) -> Option<bool> {
    let rest = &text[at..];
    let number = rest.strip_prefix(|c| is_space(c) && c != '\n').unwrap_or(rest);
    let digits = number.strip_prefix('.').unwrap_or(number);
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let end = number.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')));
    let number = number[..end.unwrap_or(number.len())].trim_end_matches(['.', ',']);
    Some(!FIND_YEAR.is_match(number))
}

/// Whether the currency that ends here stands before another number: "in 2025 USD 5 million".
fn belongs_to_next(text: Hay, at: usize, piece: &Piece) -> bool {
    let rest = &text[at..];
    let space = rest.chars().next().filter(|c| is_space(*c) && *c != '\n');
    let number = &rest[space.map_or(0, char::len_utf8)..];
    if !number.starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    let length = number.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','));
    let end = text.len() - number.len() + length.unwrap_or(number.len());
    // In "500 USD 200 EUR" each comes after its number.
    let word = word_from(&text, end).map(|(start, end)| &text[start..end]);
    let name = word.map(|w| w.trim_end_matches('.'));
    if piece.scale && !piece.before && !name.is_some_and(is_scale) {
        return false; // "5 million EUR 2024", "1.5B Euro 1.1090"
    }
    !name.is_some_and(is_money)
}

/// One text, being searched.
struct Search<'t> {
    text: Hay<'t>,
    /// With the settings, and without the unit.
    reader: Reader,
    unit: Option<Scale>,
    /// "in millions", if the text says that itself.
    stated: String,
}

impl Search<'_> {
    fn read(&self, piece: &Piece, lead: &str, loss: &str) -> Found {
        let text = self.text;
        let written = &text[piece.start..piece.end];
        let mut near = text.part(back(&text, piece.start, 40, 0), piece.start);
        let mut about = false;
        let either = FIND_EITHER_SIGN.find(near, 0).is_some();
        let mut minus = String::new();
        // "About minus 5%" and "minus about 5%"
        for _ in 0..2 {
            let said = FIND_APPROXIMATE.find(near, 0);
            if let Some((start, _)) = said.filter(|_| !FIND_ENGLISH_FAST.is_match(near)) {
                near = near.part(0, start);
                about = true;
            }
            if let (true, Some(said)) = (minus.is_empty(), FIND_MINUS.groups(near, 0)) {
                minus = said.get(1).unwrap_or("").into();
                near = near.part(0, said.start());
            }
        }
        // "€10 million minus €3 million"
        let subtracted = !minus.is_empty() && ends_in_amount(&near);
        if let (true, Some(said)) = (minus.is_empty(), FIND_MINUS_AFTER.groups(text, piece.end)) {
            minus = said.get(1).unwrap_or("").into();
        }
        let limit = FIND_LIMIT.groups(near, 0);
        about = about || FIND_ABOUT_AFTER.find(text, piece.end).is_some();
        let about = if about { "about " } else { "" };
        let spaced = spaces(written);
        let mut reading = self.reader.diagnose(&format!("{about}{lead}{spaced}"));

        let money = piece.before || piece.after || self.reader.has_currency();
        if let (false, true, false, Some(amount)) =
            (piece.letter.is_empty(), piece.apart, money, &reading.amount)
        {
            reading = Diagnostic::unclear(
                written,
                format!(
                    "{} in {} may be a scale or a word of its own",
                    quoted(&piece.letter),
                    quoted(written)
                ),
                vec![amount.low.to_string(), piece.digits.clone()],
            );
        }
        let mut notes: Vec<Note> = Vec::new();
        let unscaled = piece.bare || !(piece.scale || piece.percent);
        if !piece.listed.is_empty() {
            reading = self.in_a_list(reading, written, piece, &mut notes);
        } else if (piece.before || piece.after) && unscaled {
            match &self.unit {
                Some(unit) if unit.places > 0 => {
                    reading = self.in_the_unit(reading, piece, unit, &mut notes);
                }
                _ => {
                    let plain =
                        reading.amount.as_ref().is_some_and(|a| !a.high.is_zero() && !has_cents(a));
                    let one = || FIND_ONE_AFTER.find(text, piece.end).is_some();
                    if !self.stated.is_empty() && plain && !one() {
                        notes.push(Note::new(
                            NoteCode::StatedUnit,
                            format!(
                            "the text says {}: pass it as the header if that covers this amount",
                            quoted(&self.stated)
                        ),
                        ));
                    }
                }
            }
        }
        if !piece.letter.is_empty() && !money && !piece.percent {
            notes.push(Note::new(
                NoteCode::LetterAsScale,
                format!(
                    "{} was taken as a scale; no currency says that this is money",
                    quoted(&piece.letter)
                ),
            ));
        }
        let word = match limit.as_ref().and_then(|l| l.get(1)) {
            Some(word) => one_spaced(word),
            None => FIND_LIMIT_AFTER.find(text, piece.end).map_or(String::new(), |(start, end)| {
                text[start..end].trim_matches([' ', ',', '(', '-']).into()
            }),
        };
        if !word.is_empty() {
            notes.push(Note::new(
                NoteCode::Limit,
                format!("{} makes this a limit, not the amount itself", quoted(&word)),
            ));
        }
        if piece.dashed {
            notes.push(Note::new(
                NoteCode::DashBefore,
                "the dash before it was taken as part of the sentence, not as a minus",
            ));
        }
        if let Some((start, end)) = FIND_RATE_AFTER.find(text, piece.end) {
            let rate = quoted(&one_spaced(&text[start..end]));
            notes.push(Note::new(NoteCode::Rate, format!("{rate} after it makes this a rate")));
        }
        let bracketed = text[..piece.start].ends_with('(') && text[piece.end..].starts_with(')');
        if bracketed && !piece.scale && !piece.percent {
            notes.push(Note::new(
                NoteCode::InBrackets,
                "it is in brackets, which in accounts make an amount negative",
            ));
        }
        reading = self.basis(reading, piece, near, &mut notes);
        let zero = Decimal::default();
        if either {
            reading = either_sign(reading, written, "it may be above or below zero");
        } else if !minus.is_empty() {
            reading = in_minus(reading, written, &minus, subtracted, &mut notes);
        } else if !loss.is_empty() && reading.amount.as_ref().is_some_and(|a| a.high > zero) {
            let loss = quoted(loss);
            notes.push(Note::new(
                NoteCode::LossInWords,
                format!("{loss} may put it below zero: it was read as it is written"),
            ));
        }
        Found {
            text: written.into(),
            start: piece.start,
            end: piece.end,
            reading: with(reading, written, notes),
            limit: word,
        }
    }

    /// `reading`, gross or net if a word beside the amount says so.
    fn basis(
        &self,
        reading: Diagnostic,
        piece: &Piece,
        near: Hay,
        notes: &mut Vec<Note>,
    ) -> Diagnostic {
        let Some(amount) = &reading.amount else { return reading };
        let after = FIND_BASIS_AFTER.groups(self.text, piece.end);
        let follows = after.is_some();
        let Some(said) = after.or_else(|| FIND_BASIS_BEFORE.groups(near, 0)) else {
            return reading;
        };
        let said = said.get(1).unwrap_or("");
        let gross = matches!(said.to_lowercase().as_str(), "gross" | "brutto");
        let basis = if gross { Basis::Gross } else { Basis::Net };
        if ![Basis::Unspecified, basis].contains(&amount.basis) {
            let own = amount.basis.as_str();
            let reason = format!("the text says {} beside it, not {own}", quoted(said));
            return Diagnostic::refused(&reading.text, reason);
        }
        if !follows {
            // It may belong to other words, as in "Films gross $5 million".
            notes.push(Note::new(
                NoteCode::BasisBefore,
                format!("{} before it was taken to be about this amount", quoted(said)),
            ));
        }
        let amount = reading.amount.map(|a| a.with_basis(basis));
        Diagnostic { amount, ..reading }
    }

    /// The reading of an amount whose list ends in a scale.
    fn in_a_list(
        &self,
        alone: Diagnostic,
        written: &str,
        piece: &Piece,
        notes: &mut Vec<Note>,
    ) -> Diagnostic {
        let Some(amount) = alone.amount.as_ref().filter(|a| !a.low.is_zero()) else {
            return alone;
        };
        let listed = quoted(&piece.listed);
        let shared = self.reader.diagnose(&format!("{} {}", spaces(written), piece.listed));
        let last = self.reader.diagnose(&format!("{} {}", piece.last, piece.listed));
        let (Some(own), Some(last)) = (&shared.amount, &last.amount) else { return alone };
        let (own_size, last_size) = (own.low.abs(), last.low.abs());
        let (small, large) =
            if own_size < last_size { (own_size, last_size) } else { (last_size, own_size) };
        if large > small.shift(1) {
            return Diagnostic::unclear(
                written,
                format!(
                    "{} may be written out in full, or share {listed} with the end of its list",
                    quoted(written)
                ),
                vec![amount.low.to_string(), own.low.to_string()],
            );
        }
        notes.push(Note::new(
            NoteCode::ScaleFromList,
            format!("{listed} was taken from the end of the list it is in"),
        ));
        approximately(shared, amount.approximate)
    }

    /// The reading of an amount without a scale in a text that states one.
    fn in_the_unit(
        &self,
        alone: Diagnostic,
        piece: &Piece,
        unit: &Scale,
        notes: &mut Vec<Note>,
    ) -> Diagnostic {
        let Some(amount) = alone.amount.as_ref().filter(|a| !a.high.is_zero()) else {
            return alone;
        };
        let written = &self.text[piece.start..piece.end];
        let scaled = self.reader.clone().scale(unit.clone()).diagnose(&spaces(written));
        let stated = if unit.text.is_empty() {
            format!("a multiplier of {}", Decimal::ten_to(unit.places as i32))
        } else {
            unit.text.clone()
        };
        let Some(own) = &scaled.amount else {
            return Diagnostic { text: written.into(), ..scaled };
        };
        let unclear = || {
            Diagnostic::unclear(
                written,
                format!(
                    "{} may be written out in full, or be in the unit of the text, {}",
                    quoted(written),
                    quoted(&stated)
                ),
                vec![amount.low.to_string(), own.low.to_string()],
            )
        };
        let as_written = Note::new(
            NoteCode::AsWritten,
            format!("it was read as it stands, and not as {}", quoted(&stated)),
        );
        // Currencies with small units, whose amounts run to a thousand times as many.
        let large = [
            "JPY", "KRW", "IDR", "VND", "INR", "PKR", "LKR", "HUF", "CLP", "COP", "NGN", "PHP",
            "TWD",
        ];
        let size = if amount.currency.is_some_and(|c| large.contains(&c.as_str())) { 3 } else { 0 };
        let (high, total) = (amount.high.abs(), own.high.abs());
        let above = |own: i32, all: i32| {
            high.cmp(&Decimal::ten_to(own + size)) != Ordering::Less
                && total.cmp(&Decimal::ten_to(all + size)) != Ordering::Less
        };
        if FIND_ONE_AFTER.find(self.text, piece.end).is_some() {
            notes.push(as_written);
            return alone;
        }
        if has_cents(amount) {
            if unit.places > 6 {
                return unclear();
            }
            notes.push(as_written);
            return alone;
        }
        if above(6, 12) {
            notes.push(as_written);
            return alone;
        }
        let from = back(&self.text, piece.start, 90, 0);
        if above(5, 11) || FIND_ONE_BEFORE.find(self.text.part(0, piece.start), from).is_some() {
            return unclear();
        }
        notes.push(Note::new(
            NoteCode::UnitOfText,
            format!("the unit of the text was used: {stated}"),
        ));
        let approximate = amount.approximate;
        approximately(scaled, approximate)
    }
}

/// For each piece the words that make it a loss, or "".
fn losses(text: Hay, pieces: &[(Piece, &'static str)]) -> Vec<String> {
    if !FIND_LOSS_WORD.is_match(text) {
        return vec![String::new(); pieces.len()];
    }
    // The amount before, if the sentence spoke of a loss there: where it ends, the words, and
    // whether it was how much the loss changed.
    let mut last: Option<(usize, String, bool)> = None;
    let one = |(piece, _): &(Piece, &'static str)| {
        if !piece.counts() {
            return String::new();
        }
        let before = text.part(back(&text, piece.start, 120, 0), piece.start);
        let (mut words, mut is_change) = (String::new(), false);
        let said = FIND_LOSS_WORD.is_match(before).then(|| FIND_LOSS.groups(before, 0));
        if let Some(said) = said.flatten() {
            words = one_spaced(said.get(1).unwrap_or(""));
            is_change = FIND_LOSS_MOVED_BY.is_match(&words);
        } else if let Some(said) = FIND_LOSS_AFTER.groups(text, piece.end) {
            words = one_spaced(said.get(1).unwrap_or(""));
        } else if let Some((end, loss, changed)) = &last {
            if *end <= piece.start && text[*end..piece.start].len() <= 240 {
                let between = text.part(*end, piece.start);
                let years = || FIND_LOSS_YEARS.find(text, piece.end).is_some();
                // "Decreased $4 million, or 44%"
                let again = FIND_LOSS_AGAIN.is_match(between);
                is_change =
                    FIND_LOSS_CHANGE.is_match(between) && piece.percent || *changed && again;
                if is_change
                    || FIND_LOSS_GOES_ON.is_match(between)
                    || (!piece.percent && again)
                    || (FIND_LOSS_AND.is_match(between) && years())
                {
                    words.clone_from(loss);
                }
            }
        }
        if !words.is_empty() && FIND_PROFIT_AFTER.find(text, piece.end).is_some() {
            words.clear();
        }
        last = (!words.is_empty()).then(|| (piece.end, words.clone(), is_change));
        if is_change {
            words.clear();
        }
        words
    };
    pieces.iter().map(one).collect()
}

/// Whether an amount or a number stands at the end of `text`, but for a year.
fn ends_in_amount(text: &str) -> bool {
    let text = text.trim_end_matches(is_space);
    let word = &text[text.rfind(is_space).map_or(0, |at| next_char(text, at))..];
    let bare = word.trim_end_matches(['.', ',']);
    let number = bare.starts_with(|c: char| c.is_ascii_digit()) && !FIND_YEAR.is_match(bare);
    let marked = bare.starts_with(|c| MARKS.contains(c)) || bare.ends_with(|c| MARKS.contains(c));
    number
        || marked
        || bare.ends_with('%')
        || (!bare.is_empty() && (is_scale(bare) || is_money(bare)))
}

/// An amount of which the text does not say whether it is above or below zero.
fn either_sign(reading: Diagnostic, written: &str, why: &str) -> Diagnostic {
    let Some(amount) = reading.amount.as_ref().filter(|a| !a.high.is_zero()) else {
        return reading;
    };
    let readings = vec![amount.high.negated().to_string(), amount.high.to_string()];
    Diagnostic::unclear(
        written,
        format!("the sign of {} is unclear: {why}", quoted(written)),
        readings,
    )
}

/// The reading of an amount with "minus" or "negative" beside it.
fn in_minus(
    reading: Diagnostic,
    written: &str,
    word: &str,
    subtracted: bool,
    notes: &mut Vec<Note>,
) -> Diagnostic {
    let word = quoted(word);
    let Some(amount) = reading.amount.as_ref().filter(|a| !a.high.is_zero()) else {
        return reading;
    };
    if amount.is_range() {
        let reason = format!("{}: ranges of negative amounts are not read", quoted(written));
        return Diagnostic::refused(written, reason);
    }
    if amount.low.is_negative() {
        return either_sign(reading, written, &format!("it has a minus, and {word} beside it"));
    }
    if subtracted {
        let why = format!("{word} may subtract it from the amount before");
        return either_sign(reading, written, &why);
    }
    notes.push(Note::new(
        NoteCode::MinusInWords,
        format!("{word} beside it was taken as its minus"),
    ));
    let value = amount.low.negated();
    let amount = Amount { low: value.clone(), high: value, ..amount.clone() };
    Diagnostic { amount: Some(amount), ..reading }
}

fn has_cents(amount: &Amount) -> bool {
    amount.quantum.as_ref().is_some_and(|q| q.exponent() < -1)
}

/// `reading`, approximate or not: "about" stands outside the amount.
fn approximately(reading: Diagnostic, approximate: bool) -> Diagnostic {
    let amount = reading.amount.map(|a| Amount { approximate, ..a });
    Diagnostic { amount, ..reading }
}

fn with(reading: Diagnostic, written: &str, notes: Vec<Note>) -> Diagnostic {
    let Some(mut amount) = reading.amount else {
        return Diagnostic { text: written.into(), ..reading };
    };
    let status = if notes.is_empty() { reading.status } else { Status::Assumed };
    if !notes.is_empty() {
        amount.confidence = amount.confidence.min(0.8);
    }
    amount.text = written.into();
    amount.notes.extend(notes);
    let notes = amount.notes.clone();
    Diagnostic {
        text: written.into(),
        status,
        amount: Some(amount),
        reason: String::new(),
        readings: Vec::new(),
        notes,
    }
}

/// `written` with one plain space for each run of white space. The spaces that group digits stay.
fn spaces(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut open = false;
    for c in written.chars() {
        let space = is_space(c) && !matches!(c, '\u{a0}' | '\u{202f}' | '\u{2009}');
        if !space {
            out.push(c);
        } else if !open {
            out.push(' ');
        }
        open = space;
    }
    out
}
