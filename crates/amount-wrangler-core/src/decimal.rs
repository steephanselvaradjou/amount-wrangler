//! Exact decimal numbers of any length.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use smallvec::{smallvec, SmallVec};

/// Most numbers fit without memory of their own, which costs more than all else done with them.
type Digits = SmallVec<[u8; 24]>;

/// An exact decimal number: its digits, and the power of ten of the last one.
///
/// Like Python's `Decimal` it keeps the zeros it was written with, so `5.00` prints as `5.00`,
/// and it is equal to `5`.
///
/// ```
/// use amount_wrangler::Decimal;
/// let value: Decimal = "1234.50".parse().unwrap();
/// assert_eq!(value.to_string(), "1234.50");
/// assert_eq!(value, "1234.5".parse().unwrap());
/// assert_eq!(Decimal::from(5).to_i128(), Some(5));
/// ```
#[derive(Clone, Default)]
pub struct Decimal {
    negative: bool,
    /// From the first digit to the last, each 0 to 9, and none at all for zero.
    digits: Digits,
    exponent: i32,
}

/// The text is not a number such as `-1234.50`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotADecimal;

impl fmt::Display for NotADecimal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("not a decimal number such as -1234.50")
    }
}

impl std::error::Error for NotADecimal {}

/// How far from 1 the last digit may be, as a power of ten. Nothing real comes near.
const FARTHEST: i32 = 1_000_000;

/// Adding 1E+999999 to 0.01 exactly would need a million digits. Nothing real comes near.
const MOST_DIGITS: i64 = 10_000;

impl Decimal {
    pub const ZERO: Decimal =
        Decimal { negative: false, digits: SmallVec::new_const(), exponent: 0 };

    fn new(negative: bool, mut digits: Digits, exponent: i32) -> Decimal {
        let zeros = digits.iter().take_while(|&&d| d == 0).count();
        if zeros > 0 {
            digits.drain(..zeros);
        }
        Decimal { negative, digits, exponent }
    }

    /// The number with these digits before and after its point. Commas do not count.
    pub(crate) fn grouped(whole: &str, fraction: &str) -> Decimal {
        let digits = whole.bytes().chain(fraction.bytes()).filter(u8::is_ascii_digit);
        Decimal::new(false, digits.map(|b| b - b'0').collect(), -(fraction.len() as i32))
    }

    /// Ten to the power of `places`.
    pub(crate) fn ten_to(places: i32) -> Decimal {
        Decimal { negative: false, digits: smallvec![1], exponent: places }
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// Whether it is below zero.
    pub fn is_negative(&self) -> bool {
        self.negative && !self.is_zero()
    }

    /// The power of ten of the last digit: -2 for `5.00`.
    pub fn exponent(&self) -> i32 {
        self.exponent
    }

    /// The power of ten of the first digit: 3 for `1234.5`.
    pub(crate) fn adjusted(&self) -> i32 {
        self.exponent + self.digits.len().max(1) as i32 - 1
    }

    pub fn abs(&self) -> Decimal {
        Decimal { negative: false, ..self.clone() }
    }

    /// The same number with the other sign. Zero has none.
    pub fn negated(&self) -> Decimal {
        Decimal { negative: !self.negative && !self.is_zero(), ..self.clone() }
    }

    /// The number times ten to the `places`, exact and written out in full.
    ///
    /// # Panics
    ///
    /// If its last digit would be a million places from the point or more.
    pub fn shift(&self, places: i32) -> Decimal {
        if !self.is_zero() {
            near(self.exponent, places);
        }
        self.by(places)
    }

    /// [`Decimal::shift`] by the few places of a unit, which may lead a little beyond the limit.
    pub(crate) fn by(&self, places: i32) -> Decimal {
        if self.is_zero() {
            return Decimal::ZERO;
        }
        let mut new = self.clone();
        new.exponent = new.exponent.saturating_add(places);
        if new.exponent > 0 {
            new.digits.resize(new.digits.len() + new.exponent as usize, 0);
            new.exponent = 0;
        }
        if places != 0 {
            while new.exponent < 0 && new.digits.last() == Some(&0) {
                new.digits.pop();
                new.exponent += 1;
            }
        }
        new
    }

    /// The same number times ten to the `places`, with the digits it has: `5.0` moved by 2 is
    /// `5.0` with its last digit in the tens. [`Decimal::shift`] writes it out in full.
    ///
    /// # Panics
    ///
    /// If its last digit would be a million places from the point or more.
    pub fn moved(mut self, places: i32) -> Decimal {
        self.exponent = near(self.exponent, places);
        self
    }

    /// The digits down to the power of ten `lowest`, which is not above the last digit's.
    fn down_to(&self, lowest: i32) -> Digits {
        let mut digits = self.digits.clone();
        digits.resize(digits.len() + (self.exponent - lowest) as usize, 0);
        digits
    }

    /// `self + other` with no rounding. None if they are so far apart in size that the sum would
    /// have over ten thousand digits.
    pub fn checked_add(&self, other: &Decimal) -> Option<Decimal> {
        let lowest = self.exponent.min(other.exponent);
        let highest = i64::from(self.adjusted().max(other.adjusted()));
        if highest - i64::from(lowest) + 2 > MOST_DIGITS {
            return None;
        }
        // An exponent far above the other's makes room for zeros that a zero does not need.
        let (a, b) = match (self.is_zero(), other.is_zero()) {
            (true, true) => return Some(Decimal { exponent: lowest, ..Decimal::ZERO }),
            (true, false) => (Digits::new(), other.down_to(lowest)),
            (false, true) => (self.down_to(lowest), Digits::new()),
            (false, false) => (self.down_to(lowest), other.down_to(lowest)),
        };
        if self.negative == other.negative || a.is_empty() || b.is_empty() {
            let negative = if a.is_empty() { other.negative } else { self.negative };
            return Some(Decimal::new(negative, sum(&a, &b), lowest));
        }
        let order = a.len().cmp(&b.len()).then_with(|| a.cmp(&b));
        Some(match order {
            Ordering::Equal => Decimal { exponent: lowest, ..Decimal::ZERO },
            Ordering::Greater => Decimal::new(self.negative, difference(&a, &b), lowest),
            Ordering::Less => Decimal::new(other.negative, difference(&b, &a), lowest),
        })
    }

    /// The number with its last digit at the power of ten `last`, halves away from zero.
    pub(crate) fn round_to(&self, last: i32) -> Decimal {
        if self.is_zero() || self.exponent >= last {
            let digits = if self.is_zero() { Digits::new() } else { self.down_to(last) };
            return Decimal { negative: self.negative, digits, exponent: last };
        }
        let cut = (last - self.exponent) as usize;
        if cut > self.digits.len() {
            return Decimal { negative: self.negative, digits: Digits::new(), exponent: last };
        }
        let (kept, rest) = self.digits.split_at(self.digits.len() - cut);
        let digits = if rest[0] >= 5 { sum(kept, &[1]) } else { Digits::from_slice(kept) };
        Decimal { negative: self.negative, digits, exponent: last }
    }

    /// `self / other` to `length` digits, halves to the even digit. For numbers above zero.
    pub(crate) fn divide(&self, other: &Decimal, length: usize) -> Decimal {
        if self.is_zero() || other.is_zero() {
            return Decimal::ZERO;
        }
        if self.digits.len().max(other.digits.len()) <= 18 && length <= 9 {
            return self.divide_small(other, length);
        }
        let mut left: Digits = Digits::new();
        let mut digits: Digits = Digits::new();
        let mut from = self.digits.iter();
        let usual = self.exponent - other.exponent;
        let mut exponent = usual + self.digits.len() as i32;
        while digits.len() < length {
            let next = from.next();
            if next.is_none() && left.is_empty() {
                break;
            }
            if !left.is_empty() || next.is_some_and(|&d| d > 0) {
                left.push(next.copied().unwrap_or(0));
            }
            exponent -= 1;
            let mut digit = 0;
            while !less(&left, &other.digits) {
                left = difference(&left, &other.digits);
                let zeros = left.iter().take_while(|&&d| d == 0).count();
                left.drain(..zeros);
                digit += 1;
            }
            if digit > 0 || !digits.is_empty() {
                digits.push(digit);
            }
        }
        // What is left decides the last digit: more than half, half, or less.
        let more = from.clone().any(|&d| d > 0);
        left.push(from.next().copied().unwrap_or(0));
        let exact = !more && left.iter().all(|&d| d == 0);
        let twice = sum(&left, &left);
        let mut ten = other.digits.clone();
        ten.push(0);
        let zeros = twice.iter().take_while(|&&d| d == 0).count();
        let twice = &twice[zeros..];
        let up = if twice == ten.as_slice() {
            more || digits.last().is_some_and(|d| d % 2 == 1)
        } else {
            !less(twice, &ten)
        };
        if up && digits.len() == length {
            digits = sum(&digits, &[1]);
            if digits.len() > length {
                digits.pop();
                exponent += 1;
            }
        }
        // As in Python, only an exact answer loses the zeros at its end.
        while exact && exponent < usual && digits.last() == Some(&0) {
            digits.pop();
            exponent += 1;
        }
        Decimal { negative: false, digits, exponent }
    }

    /// The same for numbers that fit a machine's.
    fn divide_small(&self, other: &Decimal, length: usize) -> Decimal {
        let whole = |d: &Decimal| d.digits.iter().fold(0u128, |n, &d| n * 10 + u128::from(d));
        let (above, below) = (whole(self), whole(other));
        let usual = self.exponent - other.exponent;
        // Enough zeros for `length` digits, or one more.
        let zeros = (length + other.digits.len()).saturating_sub(self.digits.len());
        let above = above * 10u128.pow(zeros as u32);
        let (mut value, mut left) = (above / below, above % below);
        let mut exponent = usual - zeros as i32;
        let most = 10u128.pow(length as u32);
        // What is cut off goes to `left`, which is only compared with half of `unit`.
        let mut unit = below;
        while value >= most {
            left += unit * (value % 10);
            unit *= 10;
            value /= 10;
            exponent += 1;
        }
        let exact = left == 0;
        if left * 2 > unit || (left * 2 == unit && value % 2 == 1) {
            value += 1;
            if value == most {
                value /= 10;
                exponent += 1;
            }
        }
        while exact && exponent < usual && value % 10 == 0 {
            value /= 10;
            exponent += 1;
        }
        let digits = value.to_string().bytes().map(|b| b - b'0').collect();
        Decimal { negative: false, digits, exponent }
    }

    /// The number as `digits` and the power of ten of the last one: `-1234.50` is `-123450` and -2.
    pub fn digits_and_exponent(&self) -> (String, i32) {
        (Decimal { exponent: 0, ..self.clone() }.to_string(), self.exponent)
    }

    /// The closest `f64`. An `f64` cannot hold most decimals exactly.
    pub fn to_f64(&self) -> f64 {
        let digits: String = self.digits.iter().map(|d| char::from(b'0' + d)).collect();
        let sign = if self.negative { "-" } else { "" };
        format!("{sign}0{digits}e{}", self.exponent).parse().unwrap_or(f64::NAN)
    }

    /// The whole number it is. None if it has a fraction or does not fit.
    pub fn to_i128(&self) -> Option<i128> {
        let mut value: i128 = 0;
        for (i, &digit) in self.digits.iter().enumerate() {
            let place = self.exponent + (self.digits.len() - 1 - i) as i32;
            if place < 0 {
                if digit > 0 {
                    return None;
                }
                continue;
            }
            // Below zero, where there is room for one more.
            value = value.checked_mul(10)?.checked_sub(i128::from(digit))?;
        }
        if value != 0 && self.exponent > 0 {
            value = value.checked_mul(10i128.checked_pow(self.exponent as u32)?)?;
        }
        if self.negative {
            Some(value)
        } else {
            value.checked_neg()
        }
    }
}

fn near(exponent: i32, places: i32) -> i32 {
    let new = exponent.saturating_add(places);
    assert!(new.abs_diff(0) <= FARTHEST.unsigned_abs(), "a decimal number too far from 1");
    new
}

/// Whether the whole number `a` is below `b`. Neither starts with a zero.
fn less(a: &[u8], b: &[u8]) -> bool {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b)) == Ordering::Less
}

fn sum(a: &[u8], b: &[u8]) -> Digits {
    let length = a.len().max(b.len()) + 1;
    let mut out = smallvec![0; length];
    let mut carry = 0;
    for i in 0..length {
        let digit = |of: &[u8]| of.len().checked_sub(i + 1).map_or(0, |at| of[at]);
        let place = digit(a) + digit(b) + carry;
        out[length - 1 - i] = place % 10;
        carry = place / 10;
    }
    if out[0] == 0 {
        out.remove(0);
    }
    out
}

/// `a - b`, where `a` is not below `b`.
fn difference(a: &[u8], b: &[u8]) -> Digits {
    let mut out = Digits::from_slice(a);
    let mut borrow = 0;
    for i in 0..a.len() {
        let take = b.len().checked_sub(i + 1).map_or(0, |at| b[at]) + borrow;
        let place = &mut out[a.len() - 1 - i];
        borrow = u8::from(*place < take);
        *place = *place + 10 * borrow - take;
    }
    out
}

impl FromStr for Decimal {
    type Err = NotADecimal;

    fn from_str(text: &str) -> Result<Decimal, NotADecimal> {
        let bare = text.strip_prefix('-');
        let rest = bare.or(text.strip_prefix('+')).unwrap_or(text);
        let (whole, fraction) = rest.split_once('.').unwrap_or((rest, ""));
        if whole.is_empty() && fraction.is_empty() {
            return Err(NotADecimal);
        }
        let mut digits = Digits::with_capacity(rest.len());
        for c in whole.bytes().chain(fraction.bytes()) {
            if !c.is_ascii_digit() {
                return Err(NotADecimal);
            }
            digits.push(c - b'0');
        }
        Ok(Decimal::new(bare.is_some(), digits, -(fraction.len() as i32)))
    }
}

macro_rules! from_whole {
    ($($kind:ty)*) => {$(
        impl From<$kind> for Decimal {
            fn from(value: $kind) -> Decimal {
                value.to_string().parse().unwrap_or_default()
            }
        }
    )*};
}
from_whole!(i32 i64 i128 u32 u64 u128);

impl fmt::Display for Decimal {
    /// As for the numbers of Rust: `{:.2}` rounds to two decimals, halves away from zero, and
    /// `{:>12}`, `{:012}` and `{:+}` do what they do there.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(digits) = f.precision() {
            let rounded = self.round_to(-(digits.min(FARTHEST as usize) as i32));
            return f.pad_integral(!rounded.is_negative(), "", &rounded.unsigned());
        }
        f.pad_integral(!self.is_negative(), "", &self.unsigned())
    }
}

impl Decimal {
    fn unsigned(&self) -> String {
        let mut out = String::with_capacity(self.digits.len() + 3);
        let length = self.digits.len() as i32;
        let whole = length + self.exponent;
        if self.is_zero() || whole <= 0 {
            out.push('0');
        }
        for (i, digit) in self.digits.iter().enumerate() {
            let i = i as i32;
            if i == whole.max(0) && self.exponent < 0 {
                out.push('.');
                out.extend(std::iter::repeat_n('0', (-whole).max(0) as usize));
            }
            out.push(char::from(b'0' + digit));
        }
        if self.is_zero() && self.exponent < 0 {
            out.push('.');
            out.extend(std::iter::repeat_n('0', -self.exponent as usize));
        }
        if !self.is_zero() && self.exponent > 0 {
            out.extend(std::iter::repeat_n('0', self.exponent as usize));
        }
        out
    }
}

impl fmt::Debug for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Decimal({self})")
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Decimal) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Decimal {}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Decimal) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Decimal) -> Ordering {
        let sign = |d: &Decimal| i8::from(!d.is_zero()) * if d.negative { -1 } else { 1 };
        let by_sign = sign(self).cmp(&sign(other));
        if by_sign != Ordering::Equal || self.is_zero() {
            return by_sign;
        }
        let size = self.adjusted().cmp(&other.adjusted()).then_with(|| {
            let length = self.digits.len().max(other.digits.len());
            let digit = |d: &Decimal, i: usize| d.digits.get(i).copied().unwrap_or(0);
            (0..length)
                .map(|i| digit(self, i).cmp(&digit(other, i)))
                .find(|o| *o != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        });
        if self.negative {
            size.reverse()
        } else {
            size
        }
    }
}

impl std::hash::Hash for Decimal {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // 5 and 5.00 are equal, so the zeros at the end do not count.
        let used = self.digits.iter().rposition(|&d| d > 0).map_or(0, |i| i + 1);
        self.is_negative().hash(state);
        self.digits[..used].hash(state);
        if used > 0 {
            self.adjusted().hash(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Decimal;

    fn d(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    #[test]
    fn prints_what_it_read() {
        for text in ["0", "5", "5.00", "0.05", "-1234.50", "0.00", "100", "0.10", "12.3"] {
            assert_eq!(d(text).to_string(), text);
        }
        assert_eq!(d("007.5").to_string(), "7.5");
        assert_eq!(d("-0").to_string(), "0");
        assert!("".parse::<Decimal>().is_err() && "1e5".parse::<Decimal>().is_err());
    }

    #[test]
    fn adds_exactly() {
        let add = |a: &str, b: &str| d(a).checked_add(&d(b)).unwrap().to_string();
        assert_eq!(add("0.1", "0.2"), "0.3");
        assert_eq!(add("99.99", "0.01"), "100.00");
        assert_eq!(add("1", "-1.00"), "0.00");
        assert_eq!(add("5", "-7.5"), "-2.5");
        assert_eq!(add("-5", "7.5"), "2.5");
        assert_eq!(add("0", "-3"), "-3");
        assert_eq!(
            add("99999999999999999999999999999999999999999", "1"),
            format!("1{}", "0".repeat(41))
        );
        assert!(Decimal::ten_to(999_999).checked_add(&d("0.01")).is_none());
    }

    #[test]
    fn shifts_rounds_and_divides() {
        assert_eq!(d("5.20").shift(7).to_string(), "52000000");
        assert_eq!(d("5.20").shift(0).to_string(), "5.20");
        assert_eq!(d("5.20").shift(-1).to_string(), "0.52");
        assert_eq!(d("1.005").round_to(-2).to_string(), "1.01");
        assert_eq!(d("0.004").round_to(-2).to_string(), "0.00");
        assert_eq!(d("0.5").round_to(0).to_string(), "1");
        assert_eq!(d("1234").round_to(2).to_string(), "1200");
        assert_eq!(d("5").round_to(-2).to_string(), "5.00");
        assert_eq!(d("1").divide(&d("3"), 6).to_string(), "0.333333");
        assert_eq!(d("2").divide(&d("3"), 6).to_string(), "0.666667");
        assert_eq!(d("1").divide(&d("8"), 6).to_string(), "0.125");
        assert_eq!(d("1000000.5").divide(&d("1"), 7).to_string(), "1000000");
        assert_eq!(d("1000001.5").divide(&d("1"), 7).to_string(), "1000002");
        // Both ways of dividing give the same.
        for (a, b) in [
            ("1", "3"),
            ("999999.5", "1"),
            ("9999995", "1"),
            ("120", "0.04"),
            ("7", "13"),
            ("1000001.5", "1"),
            ("123456789012345678", "987654321"),
            ("5", "123456789012345678"),
        ] {
            let long = format!("{b}{}", if b.contains('.') { "" } else { "." }) + &"0".repeat(30);
            assert_eq!(d(a).divide(&d(b), 6), d(a).divide(&d(&long), 6), "{a} / {b}");
        }
        assert_eq!(d("0.31").divide(&d("1343.1"), 6).to_string(), "0.000230809");
    }

    #[test]
    fn compares_and_converts() {
        assert!(
            d("5") == d("5.00") && d("-5") < d("3") && d("-5") < d("-3") && d("10") > d("9.99")
        );
        assert!(d("0") == d("-0.00") && d("0.1") < d("1"));
        assert_eq!(d("-1234.50").digits_and_exponent(), ("-123450".into(), -2));
        assert_eq!(d("-1200.00").to_i128(), Some(-1200));
        assert_eq!(d("12.5").to_i128(), None);
        assert_eq!(d("12.5").to_f64(), 12.5);
    }
}
