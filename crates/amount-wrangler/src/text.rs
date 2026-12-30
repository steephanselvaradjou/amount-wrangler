//! Small helpers for text.

use crate::pattern::{Pattern, Words};

/// `text` in quotes, as the messages show it, with what cannot be seen written as `\xa0`.
pub fn quoted(text: &str) -> String {
    let mark = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(mark);
    for c in text.chars() {
        match c {
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            _ if c == mark => {
                out.push('\\');
                out.push(c);
            }
            _ if unseen(c) => {
                let number = c as u32;
                out.push_str(&match number {
                    0..=0xff => format!("\\x{number:02x}"),
                    0x100..=0xffff => format!("\\u{number:04x}"),
                    _ => format!("\\U{number:08x}"),
                });
            }
            _ => out.push(c),
        }
    }
    out.push(mark);
    out
}

fn unseen(c: char) -> bool {
    c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e000}'..='\u{f8ff}')
}

/// Where the last `count` characters before `at` begin, but not before `floor`.
pub fn back(text: &str, at: usize, count: usize, floor: usize) -> usize {
    text[floor..at].char_indices().rev().nth(count - 1).map_or(floor, |(i, _)| floor + i)
}

/// Where the next `count` characters from `at` on end.
pub fn ahead(text: &str, at: usize, count: usize) -> usize {
    text[at..].char_indices().nth(count).map_or(text.len(), |(i, _)| at + i)
}

/// The text with each run of white space as one space.
pub fn one_spaced(text: &str) -> String {
    text.split(is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// White space, with the four separators of ASCII, as in Python.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

/// What Python's `\w` stands for.
pub fn is_word(c: char) -> bool {
    static WORD: Pattern = Pattern::search(r"\w");
    if c.is_ascii() {
        c == '_' || c.is_ascii_alphanumeric()
    } else {
        is_in(&WORD, c)
    }
}

/// A letter, or a number that is no digit, such as "²": Python's `[^\W\d_]`.
pub fn is_letter(c: char) -> bool {
    static LETTER: Pattern = Pattern::search(r"[^\W\d_]");
    if c.is_ascii() {
        c.is_ascii_alphabetic()
    } else {
        is_in(&LETTER, c)
    }
}

fn is_in(pattern: &Pattern, c: char) -> bool {
    Words::has(c).unwrap_or_else(|| pattern.is_match(&*c.encode_utf8(&mut [0; 4])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_as_the_messages_do() {
        assert_eq!(quoted("5 Cr"), "'5 Cr'");
        assert_eq!(quoted("it's"), "\"it's\"");
        assert_eq!(quoted("'\""), "'\\'\"'");
        assert_eq!(quoted("1\u{a0}000\u{202f}\n"), "'1\\xa0000\\u202f\\n'");
    }

    #[test]
    fn counts_characters_and_not_bytes() {
        let text = "a€b£";
        assert_eq!(&text[back(text, text.len(), 2, 0)..], "b£");
        assert_eq!(back(text, text.len(), 9, 0), 0);
        assert_eq!(&text[..ahead(text, 0, 2)], "a€");
        assert!(is_letter('é') && is_letter('²') && !is_letter('5') && !is_letter('٣'));
    }
}
