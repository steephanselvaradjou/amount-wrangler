//! The patterns, which are written for Python's `re`, on Rust's engines.
//!
//! Most of them look around ("not after a letter"), which `regex-automata` cannot do and
//! `fancy-regex` can, more slowly. So each such pattern gets a hint: the same pattern without
//! what makes it slow, which matches wherever the pattern does, and more often. Where the hint
//! finds nothing, the pattern cannot either.

use std::borrow::Cow;
use std::cell::Cell;
use std::ops::Deref;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::{Arc, OnceLock};

use fancy_regex::RegexInput;
use regex_automata::hybrid::dfa::{Cache, DFA};
use regex_automata::nfa::thompson::{self, WhichCaptures};
use regex_automata::util::{captures, pool::Pool, prefilter::Prefilter, syntax};
use regex_automata::{meta, Anchored, Input, MatchKind};
use regex_syntax::hir::Hir;

use crate::tree::{tree, whole, For};

thread_local! {
    /// Whether an engine has given up since `certain` began.
    static GAVE_UP: Cell<bool> = const { Cell::new(false) };
}

/// What `work` answers. None if an engine gave up meanwhile, as `fancy-regex` does after a million
/// steps: it then finds nothing where there may be something, so the answer may be wrong.
///
/// What gave up inside of an inner `certain` is that one's to report.
pub fn certain<T>(work: impl FnOnce() -> T) -> Option<T> {
    let outer = GAVE_UP.replace(false);
    let answer = work();
    (!GAVE_UP.replace(outer)).then_some(answer)
}

/// Let the `certain` around this know that something in it is not.
pub fn gave_up() {
    GAVE_UP.set(true);
}

fn known<T: Default>(found: Result<T, fancy_regex::Error>) -> T {
    found.unwrap_or_else(|_| {
        gave_up();
        T::default()
    })
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    /// Anywhere: Python's `search`, `sub` and `finditer`.
    Search,
    /// From one place on: `match`.
    Here,
    /// The whole text: `fullmatch`.
    Whole,
}

/// Which characters a text has that are part of a word, not counting those of ASCII. A pattern
/// that only has to know the Latin ones is a hundred times smaller, and much faster to set up.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Words {
    Ascii,
    Latin,
    /// Letters of other scripts, which Python and Rust agree on, and rare spaces.
    Letters,
    /// Accents on their own, raised digits and others that they do not agree on.
    Any,
    /// The Turkish `ı` and `İ`, which Python takes for an `i` where capitals do not count, and the
    /// two others that are an `s` and a `k` then.
    Dotted,
}

impl Words {
    fn of(text: &str) -> Words {
        let mut words = Words::Ascii;
        if text.is_ascii() {
            return words;
        }
        if text.contains(['ı', 'İ', 'ſ', '\u{212a}']) {
            return Words::Dotted;
        }
        for c in text.chars().filter(|c| !c.is_ascii()) {
            match c {
                'ª' | 'µ' | 'º' | 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='\u{24f}' => {
                    if words == Words::Ascii {
                        words = Words::Latin;
                    }
                }
                // Greek, Cyrillic, Vietnamese, Japanese, Chinese and Korean.
                '\u{250}'..='\u{2af}'
                | '\u{391}'..='\u{3a1}'
                | '\u{3a3}'..='\u{3f5}'
                | '\u{400}'..='\u{481}'
                | '\u{48a}'..='\u{52f}'
                | '\u{1e00}'..='\u{1eff}'
                | '\u{3041}'..='\u{3096}'
                | '\u{30a1}'..='\u{30fa}'
                | '\u{30fc}'..='\u{30fe}'
                | '\u{4e00}'..='\u{9fff}'
                | '\u{ac00}'..='\u{d7a3}'
                // Rare spaces.
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{205f}'
                | '\u{3000}' => words = Words::Letters,
                '²' | '³' | '¹' | '¼'..='¾' => return Words::Any,
                // Joiners, underscores and raised digits.
                '\u{200c}' | '\u{200d}' | '‿' | '⁀' | '⁔' => return Words::Any,
                '\u{80}'..='\u{ff}'
                | '\u{2000}'..='\u{206f}'
                | '\u{20a0}'..='\u{20cf}'
                | '\u{2190}'..='\u{23ff}'
                | '\u{3000}'..='\u{3003}'
                | '\u{3008}'..='\u{3020}'
                | '\u{ff01}'..='\u{ff0f}' => {}
                _ => return Words::Any,
            }
        }
        words
    }

    /// The kind of a text of this character.
    pub fn one(c: char) -> Words {
        Words::of(c.encode_utf8(&mut [0; 4]))
    }

    /// Whether a character that is not one of ASCII is part of a word. None if that has to be
    /// looked up.
    pub fn has(c: char) -> Option<bool> {
        match Words::one(c) {
            _ if c.is_whitespace() => Some(false),
            Words::Ascii => Some(false),
            Words::Latin | Words::Letters | Words::Dotted => Some(true),
            Words::Any => None,
        }
    }
}

/// A text to search, which has been looked at once.
#[derive(Clone, Copy)]
pub struct Hay<'t> {
    text: &'t str,
    words: Words,
}

impl<'t> Hay<'t> {
    /// A part of it, for a pattern that is not to see the rest.
    pub fn part(&self, start: usize, end: usize) -> Hay<'t> {
        Hay { text: &self.text[start..end], words: self.words }
    }
}

impl<'t> From<&'t str> for Hay<'t> {
    fn from(text: &'t str) -> Hay<'t> {
        Hay { text, words: Words::of(text) }
    }
}

impl<'t> From<&'t String> for Hay<'t> {
    fn from(text: &'t String) -> Hay<'t> {
        text.as_str().into()
    }
}

impl<'t> From<&'t Cow<'_, str>> for Hay<'t> {
    fn from(text: &'t Cow<str>) -> Hay<'t> {
        (**text).into()
    }
}

impl Deref for Hay<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        self.text
    }
}

const AROUND: [&str; 6] = ["(?=", "(?!", "(?<=", "(?<!", "(?P=", r"\1"];

enum Engine {
    Plain(meta::Regex),
    LooksAround(fancy_regex::Regex),
}

/// Whether one of `parts` is in `text`, for the compiler to work out.
const fn has_any(text: &str, parts: &[&str]) -> bool {
    let text = text.as_bytes();
    let mut at = 0;
    while at < text.len() {
        let mut which = 0;
        while which < parts.len() {
            let part = parts[which].as_bytes();
            let mut same = 0;
            while same < part.len() && at + same < text.len() && text[at + same] == part[same] {
                same += 1;
            }
            if same == part.len() {
                return true;
            }
            which += 1;
        }
        at += 1;
    }
    false
}

pub struct Pattern {
    source: &'static str,
    how: How,
    /// What the source says, known before the program runs: to look each time takes longer than
    /// many a search.
    looks_around: bool,
    has_end: bool,
    /// One for each kind of `Words`, and then one each for a text that ends in a line break:
    /// `$` also matches before that one.
    engines: [OnceLock<Engine>; 10],
    hint: OnceLock<Option<Quick>>,
}

/// Where a pattern matched, with its groups.
pub enum Groups<'t> {
    Plain(&'t str, captures::Captures),
    LooksAround(fancy_regex::Captures<'t, str>),
}

impl<'t> Groups<'t> {
    pub fn span(&self, group: usize) -> Option<(usize, usize)> {
        match self {
            Groups::Plain(_, found) => found.get_group(group).map(|s| (s.start, s.end)),
            Groups::LooksAround(found) => found.get(group).map(|m| (m.start(), m.end())),
        }
    }

    pub fn get(&self, group: usize) -> Option<&'t str> {
        match self {
            Groups::Plain(text, found) => found.get_group(group).map(|s| &text[s.start..s.end]),
            Groups::LooksAround(found) => found.get(group).map(|m| m.as_str()),
        }
    }

    pub fn name(&self, name: &str) -> Option<&'t str> {
        match self {
            Groups::Plain(text, found) => {
                found.get_group_by_name(name).map(|s| &text[s.start..s.end])
            }
            Groups::LooksAround(found) => found.name(name).map(|m| m.as_str()),
        }
    }

    pub fn start(&self) -> usize {
        self.span(0).map_or(0, |s| s.0)
    }

    pub fn end(&self) -> usize {
        self.span(0).map_or(0, |s| s.1)
    }

    pub fn whole(&self) -> &'t str {
        self.get(0).unwrap_or("")
    }

    /// The first of the named groups that took part in the match.
    pub fn first(&self, names: &[&str]) -> Option<&'t str> {
        names.iter().find_map(|name| self.name(name))
    }
}

impl Pattern {
    const fn new(source: &'static str, how: How) -> Pattern {
        let engines = [const { OnceLock::new() }; 10];
        let (looks_around, has_end) = (has_any(source, &AROUND), has_any(source, &["$"]));
        Pattern { source, how, looks_around, has_end, engines, hint: OnceLock::new() }
    }

    pub const fn search(source: &'static str) -> Pattern {
        Pattern::new(source, How::Search)
    }

    pub const fn here(source: &'static str) -> Pattern {
        Pattern::new(source, How::Here)
    }

    pub const fn whole(source: &'static str) -> Pattern {
        Pattern::new(source, How::Whole)
    }

    fn engine(&self, hay: Hay) -> &Engine {
        let ends = self.has_end && hay.text.ends_with('\n');
        let place = hay.words as usize + if ends { 5 } else { 0 };
        self.engines[place].get_or_init(|| self.compile(hay.words, ends))
    }

    fn compile(&self, words: Words, ends: bool) -> Engine {
        if words <= Words::Letters && !ends && !self.looks_around {
            let tree = tree(self.source, For::Texts(words));
            let tree = tree.map(|t| if self.how == How::Whole { whole(t) } else { t });
            if let Some(engine) = tree.and_then(|t| build(&t, self.how == How::Search).ok()) {
                return Engine::Plain(engine);
            }
        }
        self.compile_from_text(words, ends)
    }

    /// The same for any pattern and text, but slower.
    fn compile_from_text(&self, words: Words, ends: bool) -> Engine {
        let mut source = translated(self.source, words, ends);
        if self.how == How::Whole {
            source = format!(r"\A(?:{source})\z");
        }
        let engine = if AROUND.iter().any(|a| source.contains(a)) {
            fancy_regex::Regex::new(&source).map(Engine::LooksAround).map_err(|e| e.to_string())
        } else {
            let tree = syntax::parse(&source).map_err(|e| e.to_string());
            tree.and_then(|t| build(&t, true)).map(Engine::Plain)
        };
        engine.unwrap_or_else(|e| panic!("the pattern {source} is wrong: {e}"))
    }

    /// Whether a quick look says that there is no match.
    fn surely_not(&self, hay: Hay, at: usize) -> bool {
        if hay.words == Words::Dotted {
            return false;
        }
        // What the hint takes in may begin before `at`, so a search from there on has none.
        if (at > 0 && self.how == How::Search)
            || !(self.looks_around || hay.words >= Words::Letters)
        {
            return false;
        }
        let hint = self.hint.get_or_init(|| hint(&[self.source], self.how));
        hint.as_ref().is_some_and(|h| !h.may_match(self.input(hay.text, at)))
    }

    /// The first match from `at` on. What stands before `at` is seen by what looks behind.
    pub fn groups<'t>(&self, text: impl Into<Hay<'t>>, at: usize) -> Option<Groups<'t>> {
        let hay = text.into();
        if self.surely_not(hay, at) {
            return None;
        }
        match self.engine(hay) {
            Engine::Plain(regex) => {
                let mut found = regex.create_captures();
                regex.search_captures(&self.input(hay.text, at), &mut found);
                found.is_match().then_some(Groups::Plain(hay.text, found))
            }
            Engine::LooksAround(regex) => {
                known(regex.captures_input(self.around(hay.text, at))).map(Groups::LooksAround)
            }
        }
    }

    /// Like `groups`, for when only the place matters.
    pub fn find<'t>(&self, text: impl Into<Hay<'t>>, at: usize) -> Option<(usize, usize)> {
        let hay = text.into();
        if self.surely_not(hay, at) {
            return None;
        }
        match self.engine(hay) {
            Engine::Plain(regex) => {
                regex.search(&self.input(hay.text, at)).map(|m| (m.start(), m.end()))
            }
            Engine::LooksAround(regex) => {
                let found = known(regex.find_input(self.around(hay.text, at)));
                found.map(|m| (m.start(), m.end()))
            }
        }
    }

    fn input<'t>(&self, text: &'t str, at: usize) -> Input<'t> {
        let anchored = if self.how == How::Here { Anchored::Yes } else { Anchored::No };
        Input::new(text).span(at..text.len()).anchored(anchored)
    }

    fn around<'t>(&self, text: &'t str, at: usize) -> RegexInput<'t, str> {
        RegexInput::new(text).from_pos(at).anchored(self.how == How::Here)
    }

    pub fn is_match<'t>(&self, text: impl Into<Hay<'t>>) -> bool {
        let hay = text.into();
        if self.surely_not(hay, 0) {
            return false;
        }
        match self.engine(hay) {
            Engine::Plain(regex) => regex.is_match(self.input(hay.text, 0)),
            Engine::LooksAround(regex) => known(regex.is_match_input(self.around(hay.text, 0))),
        }
    }

    /// Every match, from left to right.
    pub fn all<'t>(&self, text: impl Into<Hay<'t>>) -> Vec<Groups<'t>> {
        let hay: Hay = text.into();
        let text = hay.text;
        let mut out = Vec::new();
        let mut at = 0;
        while at <= text.len() {
            let Some(found) = self.groups(hay, at) else { break };
            let (start, end) = (found.start(), found.end());
            // None of the patterns used here is meant to match nothing.
            at = if end > start { end } else { next_char(text, end) };
            if end > start {
                out.push(found);
            }
        }
        out
    }

    /// `text` with every match replaced by what `new` makes of it.
    pub fn replace_with<'t>(
        &self,
        text: &'t str,
        mut new: impl FnMut(&Groups) -> String,
    ) -> Cow<'t, str> {
        let mut out = String::new();
        let mut last = 0;
        for found in self.all(text) {
            out.push_str(&text[last..found.start()]);
            out.push_str(&new(&found));
            last = found.end();
        }
        if last == 0 {
            return Cow::Borrowed(text);
        }
        out.push_str(&text[last..]);
        Cow::Owned(out)
    }

    /// `text` with every match replaced by `new`, in which `\1` is the first group.
    pub fn replace<'t>(&self, text: &'t str, new: &str) -> Cow<'t, str> {
        self.replace_with(text, |found| {
            let mut out = String::new();
            let mut chars = new.chars();
            while let Some(c) = chars.next() {
                match (c, chars.clone().next().and_then(|d| d.to_digit(10))) {
                    ('\\', Some(group)) => {
                        chars.next();
                        out.push_str(found.get(group as usize).unwrap_or(""));
                    }
                    _ => out.push(c),
                }
            }
            out
        })
    }
}

/// Patterns with what to put in the place of each, applied one after the other.
pub struct Rules {
    parts: &'static [&'static [(Pattern, &'static str)]],
    hint: OnceLock<Option<Quick>>,
}

impl Rules {
    pub const fn new(parts: &'static [&'static [(Pattern, &'static str)]]) -> Rules {
        Rules { parts, hint: OnceLock::new() }
    }

    pub fn apply<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let hint = self.hint.get_or_init(|| {
            let all: Vec<_> =
                self.parts.iter().flat_map(|p| p.iter()).map(|r| r.0.source).collect();
            hint(&all, How::Search)
        });
        // If no rule matches the text as it is, none changes it for the next.
        let known = Words::of(text) != Words::Dotted;
        if known && hint.as_ref().is_some_and(|h| !h.may_match(Input::new(text))) {
            return Cow::Borrowed(text);
        }
        let mut now = Cow::Borrowed(text);
        for (pattern, new) in self.parts.iter().flat_map(|p| p.iter()) {
            if let Cow::Owned(changed) = pattern.replace(&now, new) {
                now = Cow::Owned(changed);
            }
        }
        now
    }
}

pub fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(text.len() + 1, |c| at + c.len_utf8())
}

fn build(tree: &Hir, anywhere: bool) -> Result<meta::Regex, String> {
    // The one-pass engine is slow to set up, and texts are short.
    let config = meta::Config::new().onepass(false).auto_prefilter(anywhere);
    let mut builder = meta::Builder::new();
    builder.configure(config).build_from_hir(tree).map_err(|e| e.to_string())
}

/// Tells whether a pattern matches somewhere, or may do so. It runs forwards only, and does not
/// know where: that takes a third of the time to set up.
struct Quick {
    dfa: Arc<DFA>,
    caches: Pool<Cache, Box<dyn Fn() -> Cache + Send + Sync + UnwindSafe + RefUnwindSafe>>,
}

impl Quick {
    fn new(tree: &Hir) -> Option<Quick> {
        let config = thompson::Config::new().utf8(false).which_captures(WhichCaptures::None);
        let nfa = thompson::Compiler::new().configure(config).build_from_hir(tree).ok()?;
        let first = Prefilter::from_hir_prefix(MatchKind::LeftmostFirst, tree);
        let config = DFA::config()
            .prefilter(first.filter(Prefilter::is_fast))
            .minimum_cache_clear_count(Some(3))
            .minimum_bytes_per_state(Some(10));
        let dfa = Arc::new(DFA::builder().configure(config).build_from_nfa(nfa).ok()?);
        let same = dfa.clone();
        Some(Quick { dfa, caches: Pool::new(Box::new(move || same.create_cache())) })
    }

    fn may_match(&self, input: Input) -> bool {
        let found = self.dfa.try_search_fwd(&mut self.caches.get(), &input.earliest(true));
        !matches!(found, Ok(None))
    }
}

const SPACE: &str =
    r"\t-\r\x1c-\x20\x{85}\x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}";
/// Without those that make a text one of `Words::Letters`.
const SPACES: &str = r"\t-\r\x1c-\x20\x{a0}\x{2000}-\x{200a}\x{202f}";
const LATIN: &str = r"A-Za-zªµºÀ-ÖØ-öø-\x{24f}";
const LETTERS: &str = r"\p{L}\p{Nl}\p{No}";

/// The pattern with what differs between Python and Rust written out.
///
/// - `\w` is any letter or number and "_"; Rust's has accents on their own, and no "²".
/// - `\s` has the four separators of ASCII too.
/// - `$` is at the end, or before a line break that ends the text (`ends`).
fn translated(source: &str, words: Words, ends: bool) -> String {
    if words >= Words::Letters {
        let source = if words == Words::Dotted { with_dotted(source) } else { source.into() };
        written_out(&source, words, ends, LETTERS, r"\p{Nd}")
    } else {
        let letters = if words == Words::Ascii { "A-Za-z" } else { LATIN };
        written_out(source, words, ends, letters, "0-9")
    }
}

/// Every `i` for which capitals do not count, with the Turkish ones beside it.
fn with_dotted(source: &str) -> String {
    let mut out = String::with_capacity(source.len() * 2);
    // Whether capitals do not count, in each of the groups that are open.
    let mut open = vec![source.starts_with("(?i)")];
    let mut i = 0;
    while let Some(c) = source[i..].chars().next() {
        let rest = &source[i..];
        let ignores = open.last().copied().unwrap_or(false);
        let mut step = c.len_utf8();
        match c {
            '\\' => step += rest[1..].chars().next().map_or(0, char::len_utf8),
            '[' => step = class_end(rest),
            '(' => {
                open.push(if rest.starts_with("(?i:") {
                    true
                } else {
                    !rest.starts_with("(?-i:") && ignores
                });
                if rest.starts_with("(?") {
                    // Up to the end of `(?:`, `(?i:`, `(?=`, `(?P<name>`.
                    step = match rest.find([':', '=', '!', '>', ')']) {
                        Some(end) if rest[..=end].ends_with(')') => {
                            open.pop();
                            end + 1
                        }
                        Some(end) => end + 1,
                        None => 1,
                    };
                }
            }
            ')' => {
                open.pop();
            }
            _ => {}
        }
        let part = &rest[..step];
        match c {
            'i' | 'I' if ignores => out.push_str("[iıİ]"),
            '[' if ignores
                && (part.contains(['i', 'I']) || part.contains("a-z") || part.contains("A-Z")) =>
            {
                out.push_str(&part[..step - 1]);
                out.push_str("ıİ]");
            }
            _ => out.push_str(part),
        }
        i += step;
    }
    out
}

fn written_out(source: &str, words: Words, ends: bool, letters: &str, digits: &str) -> String {
    let space = if words <= Words::Latin { SPACES } else { SPACE };
    let source = source
        .replace(r"[^\W\d_]", &format!("[{letters}]"))
        .replace(r"[^\W_]", &format!("[{letters}{digits}]"))
        .replace(r"[^\S\n]", &format!("[{}]", space.replace(r"\t-\r", r"\t\x0b-\r")));
    let mut out = String::with_capacity(source.len() + 64);
    let mut in_class = false;
    let mut chars = source.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let next = chars.next().unwrap_or('\\');
                let word = || format!("{letters}{digits}_");
                match (next, in_class) {
                    ('w', true) => out.push_str(&word()),
                    ('w', false) => out.push_str(&format!("[{}]", word())),
                    ('W', false) => out.push_str(&format!("[^{}]", word())),
                    ('s', true) => out.push_str(space),
                    ('s', false) => out.push_str(&format!("[{space}]")),
                    ('S', false) => out.push_str(&format!("[^{space}]")),
                    ('b', false) => out.push_str(&match words {
                        Words::Ascii | Words::Latin | Words::Letters => r"\b".to_string(),
                        Words::Any | Words::Dotted => {
                            let w = word();
                            format!("(?:(?<=[{w}])(?![{w}])|(?<![{w}])(?=[{w}]))")
                        }
                    }),
                    _ => out.extend(['\\', next]),
                }
            }
            '[' if in_class => out.push_str(r"\["),
            '$' if ends && !in_class => out.push_str(r"(?=\n?\z)"),
            _ => {
                in_class = (in_class || c == '[') && c != ']';
                out.push(c);
            }
        }
    }
    out
}

/// One quick pattern that matches wherever any of `sources` does. None if there is no such.
fn hint(sources: &[&str], how: How) -> Option<Quick> {
    let ways = sources.iter().map(|s| tree(s, For::Hint(how == How::Search)));
    let all = Hir::alternation(ways.collect::<Option<_>>()?);
    Quick::new(&if how == How::Whole { whole(all) } else { all })
}

/// How long the class is that `text` starts with, such as `[a-z]`.
fn class_end(text: &str) -> usize {
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if c == ']' && !escaped {
            return i + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_that_gives_up_is_not_taken_for_one_that_found_nothing() {
        static ENDLESS: Pattern = Pattern::search(r"(?:(?=a)(?:a|aa))+$(?<!a)");
        static EASY: Pattern = Pattern::search(r"(?<!b)a$");
        let long = "a".repeat(60);
        assert_eq!(certain(|| EASY.is_match("a") && !EASY.is_match("ba")), Some(true));
        assert_eq!(certain(|| ENDLESS.is_match(&long)), None);
        assert_eq!(certain(|| ENDLESS.find(&long, 0)), None);
        assert!(certain(|| ENDLESS.groups(&long, 0).is_some()).is_none());
        // It is forgotten once it is reported, and an inner report is not one of the outer.
        assert_eq!(certain(|| EASY.is_match("a")), Some(true));
        assert_eq!(certain(|| certain(|| ENDLESS.is_match(&long))), Some(None));
        assert_eq!(
            certain(|| certain(|| ENDLESS.is_match(&long)).unwrap_or_else(gave_up_too)),
            None
        );
    }

    #[test]
    fn a_character_is_part_of_a_word_as_in_python() {
        for space in ['\u{85}', '\u{a0}', '\u{1680}', '\u{2028}', '\u{205f}', '\u{3000}'] {
            assert_eq!(Words::has(space), Some(false), "{space:?}");
        }
        for letter in ['é', 'ſ', '\u{212a}', 'ı', 'я', '億'] {
            assert_eq!(Words::has(letter), Some(true), "{letter:?}");
        }
        assert_eq!((Words::has('€'), Words::has('²')), (Some(false), None));
    }

    /// Both ways to read a pattern give the same, and its hint never says no where it matches.
    #[test]
    fn a_pattern_read_directly_matches_what_it_matches_when_read_from_text() {
        static PATTERNS: [Pattern; 9] = [
            Pattern::search(r"(?i)\b(?P<a>loss|k[iı]lo)(?:es)?\b\s{0,2}([^\W\d_]+|[-–—]?\d{1,3})?"),
            Pattern::search(r"(?i)([^\S\n]{1,3})(?:de|é|ß)\b|[^\s.;()€]{2,}?x"),
            Pattern::search(r"(?i)[\w.'’-]+\s(?-i:[a-z])|\W(?i:US)\$|[A-Z\u00a0]{2}\S"),
            Pattern::here(r"(?i)\W*(?:(net|total)\W+)*.*?\bprofit"),
            Pattern::whole(r"(?i)\W*(sales|skill)\W*[^\d]*?"),
            Pattern::search(r"(?i)(?<![\w-])(?<!\bjob )(loss|k)(?=\s|$)"),
            Pattern::search(r"(?i)(?<=\ben\s)millions|(?<![0-9.,])(?>10\s?)(?!0)"),
            Pattern::here(r"\s{0,3}(?=[a-zé])\w+(?![^\W\d_])"),
            Pattern::whole(r"(?i)(?:[^\W_]|\s)+$"),
        ];
        const TEXTS: [&str; 16] = [
            "Net losses of €5 million",
            "a job loss, a LOSS",
            "Total – profit",
            " Skill",
            "SALES (net)\n",
            "en millions 10 5",
            "perte de 5 é",
            "l’été Straße x",
            "убыток loss 5 млн",
            "5億円 loss\u{3000}é",
            "k\u{85}loss k",
            "US$ 100\u{a0}000 AB\u{a0}c",
            "ſales, lo\u{17f}s and \u{212a}",
            "kılo KİLO loss",
            "x² loss² e\u{301} loss",
            "",
        ];
        for pattern in &PATTERNS {
            let slowly = [false, true].map(|ends| pattern.compile_from_text(Words::Dotted, ends));
            let hint = hint(&[pattern.source], pattern.how).expect("a hint");
            for text in TEXTS {
                let hay = Hay::from(text);
                let slow = match &slowly[usize::from(text.ends_with('\n'))] {
                    Engine::Plain(regex) => {
                        let mut found = regex.create_captures();
                        regex.search_captures(&pattern.input(text, 0), &mut found);
                        found.is_match().then_some(Groups::Plain(text, found))
                    }
                    Engine::LooksAround(regex) => regex
                        .captures_input(pattern.around(text, 0))
                        .expect("a short text")
                        .map(Groups::LooksAround),
                };
                let spans = |g: Option<Groups>| g.map(|g| [g.span(0), g.span(1), g.span(2)]);
                let (found, slow) = (spans(pattern.groups(hay, 0)), spans(slow));
                assert_eq!(found, slow, "{} in {text:?}", pattern.source);
                assert!(
                    pattern.looks_around || tree(pattern.source, For::Texts(hay.words)).is_some()
                );
                let known = hay.words == Words::Dotted || slow.is_none();
                assert!(known || hint.may_match(pattern.input(text, 0)), "{}", pattern.source);
            }
        }
    }

    fn gave_up_too() -> bool {
        gave_up();
        false
    }
}
