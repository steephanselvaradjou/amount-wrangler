//! The words: scales, currencies, and what each is called.

use std::borrow::Cow;
use std::ops::Deref;

use crate::error::Error;
use crate::pattern::{Pattern, Rules};
use crate::patterns::{
    VOCAB_GLUED_AFTER, VOCAB_NAMED_PATTERNS, VOCAB_OTHER_END, VOCAB_RAND, VOCAB_TAUSEND,
    VOCAB_UNIT_FIRST,
};
use crate::text::{is_space, quoted};

/// An ISO 4217 currency code.
///
/// ```
/// use amount_wrangler::Currency;
/// assert_eq!(Currency::new("eur").unwrap().as_str(), "EUR");
/// assert!(Currency::new("XYZ").is_err());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Currency([u8; 3]);

impl Currency {
    /// The currency with this code, in capitals or not. An error if ISO 4217 has none.
    pub fn new(code: &str) -> Result<Currency, Error> {
        three(code)
            .map(|c| c.map(|b| b.to_ascii_uppercase()))
            .filter(is_code)
            .map(Currency)
            .ok_or_else(|| {
                Error::Setting(format!(
                    "unknown currency code {}: use an ISO 4217 code such as \"EUR\"",
                    quoted(code)
                ))
            })
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("")
    }
}

impl std::str::FromStr for Currency {
    type Err = Error;

    fn from_str(code: &str) -> Result<Currency, Error> {
        Currency::new(code)
    }
}

impl std::fmt::Display for Currency {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(self.as_str())
    }
}

impl std::fmt::Debug for Currency {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The currencies a mark can stand for.
pub enum Currencies {
    None,
    One([Currency; 1]),
    Shared(&'static [Currency]),
}

use Currencies::Shared;

impl Deref for Currencies {
    type Target = [Currency];

    fn deref(&self) -> &[Currency] {
        match self {
            Currencies::None => &[],
            Currencies::One(one) => one,
            Shared(all) => all,
        }
    }
}

const fn code(code: &[u8; 3]) -> Currency {
    Currency(*code)
}

fn one(code: &[u8; 3]) -> Currencies {
    Currencies::One([Currency(*code)])
}

fn three(word: &str) -> Option<[u8; 3]> {
    word.as_bytes().try_into().ok()
}

/// Whether ISO 4217 has the three capitals.
pub fn is_code(code: &[u8; 3]) -> bool {
    COMMON.binary_search(code).is_ok() || RARE.binary_search(code).is_ok()
}

#[cfg(test)]
pub fn common_codes() -> impl Iterator<Item = &'static str> {
    COMMON.iter().map(|code| std::str::from_utf8(code).unwrap_or(""))
}

/// Currencies that count in small letters too.
static COMMON: [[u8; 3]; 45] = [
    *b"AED", *b"AUD", *b"BDT", *b"BHD", *b"BRL", *b"CAD", *b"CHF", *b"CNY", *b"CZK", *b"DKK",
    *b"EGP", *b"EUR", *b"GBP", *b"HKD", *b"HUF", *b"IDR", *b"ILS", *b"INR", *b"JPY", *b"KES",
    *b"KRW", *b"KWD", *b"LKR", *b"MUR", *b"MXN", *b"MYR", *b"NGN", *b"NOK", *b"NPR", *b"NZD",
    *b"OMR", *b"PHP", *b"PKR", *b"PLN", *b"QAR", *b"RUB", *b"SAR", *b"SCR", *b"SEK", *b"SGD",
    *b"THB", *b"TWD", *b"USD", *b"VND", *b"ZAR",
];
/// The rest of ISO 4217. Many are words or names in lower case ("try", "Ron"), so in a text
/// these count in capitals only.
static RARE: [[u8; 3]; 110] = [
    *b"AFN", *b"ALL", *b"AMD", *b"AOA", *b"ARS", *b"AWG", *b"AZN", *b"BAM", *b"BBD", *b"BGN",
    *b"BIF", *b"BMD", *b"BND", *b"BOB", *b"BSD", *b"BTN", *b"BWP", *b"BYN", *b"BZD", *b"CDF",
    *b"CLP", *b"COP", *b"CRC", *b"CUP", *b"CVE", *b"DJF", *b"DOP", *b"DZD", *b"ERN", *b"ETB",
    *b"FJD", *b"FKP", *b"GEL", *b"GHS", *b"GIP", *b"GMD", *b"GNF", *b"GTQ", *b"GYD", *b"HNL",
    *b"HTG", *b"IQD", *b"IRR", *b"ISK", *b"JMD", *b"JOD", *b"KGS", *b"KHR", *b"KMF", *b"KPW",
    *b"KYD", *b"KZT", *b"LAK", *b"LBP", *b"LRD", *b"LSL", *b"LYD", *b"MAD", *b"MDL", *b"MGA",
    *b"MKD", *b"MMK", *b"MNT", *b"MOP", *b"MRU", *b"MVR", *b"MWK", *b"MZN", *b"NAD", *b"NIO",
    *b"PAB", *b"PEN", *b"PGK", *b"PYG", *b"RON", *b"RSD", *b"RWF", *b"SBD", *b"SDG", *b"SHP",
    *b"SLE", *b"SOS", *b"SRD", *b"SSP", *b"STN", *b"SVC", *b"SYP", *b"SZL", *b"TJS", *b"TMT",
    *b"TND", *b"TOP", *b"TRY", *b"TTD", *b"TZS", *b"UAH", *b"UGX", *b"UYU", *b"UZS", *b"VES",
    *b"VUV", *b"WST", *b"XAF", *b"XCD", *b"XCG", *b"XOF", *b"XPF", *b"YER", *b"ZMW", *b"ZWG",
];
/// Capitals that mean something else in reports: "ALL AMOUNTS", SSP the fertiliser.
static ALSO_WORDS: [[u8; 3]; 20] = [
    *b"ALL", *b"AMD", *b"BAM", *b"BIF", *b"BOB", *b"CDF", *b"CUP", *b"CVE", *b"ERN", *b"GIP",
    *b"MDL", *b"NIO", *b"SBD", *b"SDG", *b"SLE", *b"SOS", *b"SSP", *b"STN", *b"TMT", *b"TOP",
];
pub fn scale_word(word: &str) -> Option<i32> {
    Some(match word {
        "thousand" | "thousands" | "k" | "thous" | "thsd" | "tsd" | "tausend" => 3,
        "lakh" | "lakhs" | "lac" | "lacs" => 5,
        "million" | "millions" | "mn" | "mln" | "mio" | "millionen" => 6,
        "crore" | "crores" | "cr" | "crs" => 7,
        "billion" | "billions" | "bn" | "mrd" | "mld" | "mlrd" | "milliard" | "milliards"
        | "milliarde" | "milliarden" => 9,
        "trillion" | "trillions" | "tn" | "trn" => 12,
        _ => return None,
    })
}
pub fn is_continental(word: &str) -> bool {
    matches!(
        word,
        "milliard"
            | "milliarde"
            | "milliarden"
            | "milliards"
            | "millionen"
            | "mio"
            | "mld"
            | "mlrd"
            | "mrd"
            | "tausend"
            | "tsd"
    )
}
pub fn is_unsure(word: &str) -> bool {
    matches!(
        word,
        "arab"
            | "bil"
            | "bill"
            | "hazar"
            | "kharab"
            | "man"
            | "md"
            | "mds"
            | "mia"
            | "mil"
            | "mill"
            | "mille"
            | "mills"
            | "oku"
            | "thou"
            | "ths"
            | "tril"
    )
}
fn symbol(word: &str) -> Currencies {
    match word {
        "₹" => one(b"INR"),
        "€" => one(b"EUR"),
        "£" => one(b"GBP"),
        "$" => Shared(&DOLLARS),
        "¥" => Shared(&YEN),
        "₨" => Shared(&RUPEES),
        "US$" => one(b"USD"),
        "A$" | "AU$" => one(b"AUD"),
        "C$" | "CA$" => one(b"CAD"),
        "S$" | "SG$" => one(b"SGD"),
        "HK$" => one(b"HKD"),
        "NZ$" => one(b"NZD"),
        "NT$" => one(b"TWD"),
        "MX$" => one(b"MXN"),
        "R$" => one(b"BRL"),
        "RM" => one(b"MYR"),
        "Rp" => one(b"IDR"),
        "KSh" | "Ksh" => one(b"KES"),
        "kr" | "Kr" => Shared(&KRONER),
        "zł" => one(b"PLN"),
        "Kč" => one(b"CZK"),
        "₩" => one(b"KRW"),
        "₦" => one(b"NGN"),
        "₱" => one(b"PHP"),
        "₺" => one(b"TRY"),
        "฿" => one(b"THB"),
        "₫" => one(b"VND"),
        "₪" => one(b"ILS"),
        "₽" => one(b"RUB"),
        "₴" => one(b"UAH"),
        "₵" => one(b"GHS"),
        _ => Currencies::None,
    }
}
fn currency_word(word: &str) -> Currencies {
    match word {
        "rs" | "rupee" | "rupees" => Shared(&RUPEES),
        "dollar" | "dollars" => Shared(&DOLLARS),
        "euro" | "euros" => one(b"EUR"),
        "yen" => one(b"JPY"),
        "rmb" | "yuan" | "renminbi" => one(b"CNY"),
        "ringgit" => one(b"MYR"),
        "baht" => one(b"THB"),
        "reais" => one(b"BRL"),
        "naira" => one(b"NGN"),
        "rupiah" => one(b"IDR"),
        "zloty" => one(b"PLN"),
        "rand" => one(b"ZAR"),
        "kroner" => Shared(&NOK_DKK),
        _ => Currencies::None,
    }
}
pub static DOLLARS: [Currency; 8] = [
    code(b"USD"),
    code(b"AUD"),
    code(b"CAD"),
    code(b"SGD"),
    code(b"HKD"),
    code(b"NZD"),
    code(b"TWD"),
    code(b"MXN"),
];
/// Other currencies that are written "$", with nothing before it. It is taken to be one of these only where the
/// header or the default currency says so.
static MORE_DOLLARS: [Currency; 21] = [
    code(b"ARS"),
    code(b"BBD"),
    code(b"BMD"),
    code(b"BND"),
    code(b"BSD"),
    code(b"BZD"),
    code(b"CLP"),
    code(b"COP"),
    code(b"CUP"),
    code(b"DOP"),
    code(b"FJD"),
    code(b"GYD"),
    code(b"JMD"),
    code(b"KYD"),
    code(b"LRD"),
    code(b"NAD"),
    code(b"SBD"),
    code(b"SRD"),
    code(b"TTD"),
    code(b"UYU"),
    code(b"XCD"),
];
/// Whether "$" is written for this currency anywhere.
pub fn is_dollar(currency: &Currency) -> bool {
    DOLLARS.contains(currency) || MORE_DOLLARS.contains(currency)
}
pub static RUPEES: [Currency; 6] =
    [code(b"INR"), code(b"PKR"), code(b"NPR"), code(b"LKR"), code(b"MUR"), code(b"SCR")];
pub static YEN: [Currency; 2] = [code(b"JPY"), code(b"CNY")];
pub static NOK_DKK: [Currency; 2] = [code(b"NOK"), code(b"DKK")];
pub static KRONER: [Currency; 4] = [code(b"SEK"), code(b"NOK"), code(b"DKK"), code(b"ISK")];

/// Letters whose case matters, all of them clear.
pub fn scale_letter(word: &str) -> Option<i32> {
    match word {
        "M" | "MM" => Some(6),
        "B" => Some(9),
        _ => None,
    }
}

/// Letters that are physical units too: scales only when something says it is money.
pub fn unit_letter(word: &str) -> Option<(i32, &'static str)> {
    Some(match word {
        "L" | "l" => (5, "litres"),
        "m" => (6, "metres"),
        "mm" => (6, "millimetres"),
        "b" => (9, "bits or bytes"),
        "T" | "t" => (12, "tonnes"),
        _ => return None,
    })
}

/// A first word that multiplies a second one: "lakh crore", "thousand crore".
pub fn stacks(word: &str) -> Option<i32> {
    match word {
        "hundred" | "hundreds" => Some(2),
        "thousand" => Some(3),
        "lakh" | "lac" => Some(5),
        _ => None,
    }
}

/// The power of ten of two scale words together, or None if nobody writes that.
pub fn stacked(first: &str, second: &str) -> Option<i32> {
    let outer = if matches!(first, "L" | "l") { Some(5) } else { stacks(&first.to_lowercase()) }?;
    let inner = scale_word(&second.to_lowercase())?;
    let written = if outer == 2 { matches!(inner, 3 | 5 | 6 | 7 | 9) } else { inner == 7 };
    written.then_some(outer + inner)
}

/// The power of ten a scale name stands for, as given to [`crate::Amount::to`]: 6 for "million".
pub fn exponent_of(name: &str) -> Option<i32> {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words[..] {
        [first, second] => stacked(first, second),
        [word] => {
            let small = word.to_lowercase();
            if matches!(small.as_str(), "one" | "unit" | "units") {
                return Some(0);
            }
            scale_letter(word).or(unit_letter(word).map(|u| u.0)).or_else(|| scale_word(&small))
        }
        _ => None,
    }
}

/// The currency marks of one character.
pub const MARKS: &str = "₹$€£¥₨₩₦₱₺฿₫₪₽₴₵";

/// The currencies a symbol, code or word can stand for; empty if it is none.
pub fn currency_of(token: &str) -> Currencies {
    let word = token.trim_end_matches('.');
    for name in [token, word] {
        let found = symbol(name);
        if !found.is_empty() {
            return found;
        }
    }
    if let Some(code) = three(word) {
        let capitals = code.map(|b| b.to_ascii_uppercase());
        let rare = RARE.binary_search(&code).is_ok() && ALSO_WORDS.binary_search(&code).is_err();
        if rare || COMMON.binary_search(&capitals).is_ok() {
            return Currencies::One([Currency(capitals)]);
        }
    } else if word.contains(['ı', 'ſ']) {
        // Their capitals are I and S.
        let plain = word.replace('ı', "i").replace('ſ', "s").to_ascii_uppercase();
        if let Some(code) = three(&plain).filter(|c| COMMON.binary_search(c).is_ok()) {
            return Currencies::One([Currency(code)]);
        }
    }
    if word.len() > 9 || word.is_empty() {
        return Currencies::None; // longer than every word there is
    }
    currency_word(&word.to_lowercase())
}

/// `TEUR 478` as `478 Tsd EUR`: a unit before its number goes behind it.
pub fn unit_after(text: &str) -> Cow<'_, str> {
    // "5 MEUR" and "5 MSEK" have their unit behind them already, in one word.
    let bytes = text.as_bytes();
    let glued = bytes
        .windows(3)
        .any(|w| matches!(w, [b'k' | b'K' | b'm' | b'M', b'A'..=b'Z', b'A'..=b'Z']));
    let text = if glued {
        VOCAB_GLUED_AFTER.replace_with(text, |m| {
            format!(" {} {}", million_or_thousand(m.get(1)), m.get(2).unwrap_or(""))
        })
    } else {
        Cow::Borrowed(text)
    };
    let digit = text.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    if !text[..digit].contains(|c: char| c.is_ascii_alphabetic()) {
        return text;
    }
    let found = VOCAB_UNIT_FIRST.all(&text);
    if found.is_empty() {
        return text;
    }
    let mut out = text.to_string();
    for m in found.iter().rev() {
        let get = |name| m.name(name).filter(|s| !s.is_empty());
        let unit = if let Some(kr) = get("kr") {
            kr.to_string()
        } else if let Some(glued) = get("glued") {
            format!("{} {}", million_or_thousand(Some(glued)), get("of").unwrap_or(""))
        } else if get("t").is_some() {
            format!("Tsd {}", get("oft").unwrap_or(""))
        } else {
            let scale = m.first(&["short", "full", "scale", "letter", "capital"]).unwrap_or("");
            let money = m.first(&["ofshort", "offull", "cur", "code"]).unwrap_or("");
            format!("{scale} {money}")
        };
        let written = get("number").unwrap_or("");
        let mut number = written.trim_end_matches(['.', ',']).to_string();
        // The number is what the match ends with.
        let mut end = m.end() - written.len() + number.len();
        if found.len() == 1 {
            if let Some(other) = VOCAB_OTHER_END.groups(&text, end) {
                number.push_str(other.whole()); // "TEUR 5-7"
                end = other.end();
            }
        }
        out = format!("{}{number} {unit}{}", &out[..m.start()], &out[end..]);
    }
    Cow::Owned(out)
}

fn million_or_thousand(letter: Option<&str>) -> &'static str {
    if matches!(letter, Some("M" | "m")) {
        "Mio"
    } else {
        "Tsd"
    }
}

/// `text` with dashes, quotes, invisible characters and currency names made uniform.
pub fn tidy(text: &str) -> Cow<'_, str> {
    static US: Pattern = Pattern::search(r"\bU\.\s?S\.(?:\s?A\.)?");
    static DOLLAR: Pattern = Pattern::search(r"\b(US|HK|NZ|NT) \$");
    static NAMED: Rules = Rules::new(&[&VOCAB_NAMED_PATTERNS]);

    let mut now = Cow::Borrowed(text);
    let mut apply = |change: &dyn Fn(&str) -> Option<String>| {
        if let Some(new) = change(&now) {
            now = Cow::Owned(new);
        }
    };
    let changed = |new: Cow<str>| if let Cow::Owned(new) = new { Some(new) } else { None };
    if text.chars().any(|c| same(c) != Some(c)) {
        apply(&|text| Some(text.chars().filter_map(same).collect()));
    }
    // Nothing below makes the others necessary, and most cells need none.
    if text.bytes().any(|b| b.is_ascii_alphabetic()) {
        apply(&|text| text.contains("U.").then(|| changed(US.replace(text, "US")))?);
        apply(&|text| text.contains(" $").then(|| changed(DOLLAR.replace(text, r"\1$")))?);
        apply(&|text| text.contains('T').then(|| changed(VOCAB_TAUSEND.replace(text, "Tsd ")))?);
        apply(&|text| text.contains('R').then(|| changed(VOCAB_RAND.replace(text, "ZAR ")))?);
        let names = ["dollar", "rupee", "sterling", "won", "franc"];
        apply(&|text| {
            let named = text.len() > 4 && names.iter().any(|name| has(text, name));
            named.then(|| changed(NAMED.apply(text)))?
        });
    }
    match now {
        Cow::Borrowed(text) => Cow::Borrowed(text.trim_matches(is_space)),
        Cow::Owned(text) => Cow::Owned(text.trim_matches(is_space).to_string()),
    }
}

/// Whether `text` has `name`, in capitals or not.
fn has(text: &str, name: &str) -> bool {
    text.as_bytes().windows(name.len()).any(|w| w.eq_ignore_ascii_case(name.as_bytes()))
}

/// One spelling for characters that differ only in how they were typed.
fn same(c: char) -> Option<char> {
    Some(match c {
        '–' | '—' | '−' | '‐' | '‑' => '-',
        '’' | '‘' | 'ʼ' | '`' => '\'',
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}' | '\u{2060}' => return None,
        '≈' | '∼' => '~',
        '＄' => '$',
        '％' => '%',
        '（' => '(',
        '）' => ')',
        _ => c,
    })
}
