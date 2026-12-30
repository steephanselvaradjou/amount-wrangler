//! An amount back to text that reads as the same amount.

use crate::decimal::Decimal;
use crate::error::Error;
use crate::text::quoted;
use crate::types::{joined, Amount, Basis, Kind};
use crate::vocab::{currency_of, Currency, DOLLARS, KRONER, NOK_DKK, RUPEES, YEN};

/// How digits are grouped and which scales are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    /// `52,000,000` and `52 million`
    International,
    /// `5,20,00,000` and `5.2 Cr`
    Indian,
}

/// A unit to write a column in, spelled as it is to appear.
///
/// ```
/// use amount_wrangler::Unit;
/// assert_eq!(Unit::new("bn").unwrap().places(), 9);
/// assert!(Unit::new("zillion").is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unit {
    name: &'static str,
    places: i32,
}

const UNITS: [Unit; 15] = [
    unit("one", 0),
    unit("K", 3),
    unit("thousand", 3),
    unit("L", 5),
    unit("lakh", 5),
    unit("M", 6),
    unit("mn", 6),
    unit("million", 6),
    unit("Cr", 7),
    unit("crore", 7),
    unit("B", 9),
    unit("bn", 9),
    unit("billion", 9),
    unit("T", 12),
    unit("trillion", 12),
];

const fn unit(name: &'static str, places: i32) -> Unit {
    Unit { name, places }
}

const fn step(places: i32, name: &'static str) -> (i32, &'static str) {
    (places, name)
}

impl Unit {
    /// The whole number, with no unit.
    pub const ONE: Unit = unit("one", 0);

    /// One of "K", "M", "B", "T", "L", "Cr", "mn", "bn", a full word such as "million", or "one".
    pub fn new(name: &str) -> Result<Unit, Error> {
        UNITS.into_iter().find(|u| u.name == name).ok_or_else(|| {
            let names: Vec<_> = UNITS.iter().map(|u| u.name).collect();
            Error::Setting(format!(
                "unknown unit {}: use one of {}",
                quoted(name),
                names.join(", ")
            ))
        })
    }

    pub fn as_str(&self) -> &'static str {
        self.name
    }

    /// The power of ten: 6 for million.
    pub fn places(&self) -> i32 {
        self.places
    }

    /// This unit, or the first below it that `size` is at least a tenth of.
    fn smaller(self, size: &Decimal) -> Unit {
        let ladders: [&[&str]; 5] = [
            &["Cr", "L"],
            &["crore", "lakh"],
            &["T", "B", "M"],
            &["trillion", "billion", "million"],
            &["bn", "mn"],
        ];
        let own = [self.name];
        let ladder = ladders
            .iter()
            .find_map(|l| Some(&l[l.iter().position(|n| *n == self.name)?..]))
            .unwrap_or(&own);
        let fits = |unit: &Unit| size.shift(1) >= Decimal::ten_to(unit.places);
        ladder.iter().filter_map(|name| Unit::new(name).ok()).find(fits).unwrap_or(Unit::ONE)
    }
}

/// The mark for the currency.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Symbol {
    #[default]
    Usual,
    Other(String),
    None,
}

/// How to write amounts.
///
/// As it is, every digit is kept, only rupees are written the Indian way, and what is written
/// reads back as the same amount. For a column, where every cell needs the same form, set a
/// `unit` and the number of `digits`.
///
/// ```
/// use amount_wrangler::{parse_amount, Format, Unit};
/// let amount = parse_amount("€52,340,000").unwrap();
/// assert_eq!(amount.to_string(), "€52.34 million");
/// assert_eq!(Format::new().digits(1).write(&amount).unwrap(), "~€52.3 million");
/// let column = Format::new().unit(Unit::new("M").unwrap()).digits(2);
/// assert_eq!(column.write(&amount).unwrap(), "€52.34 M");
/// ```
#[derive(Debug, Clone, Default)]
pub struct Format {
    style: Option<Style>,
    digits: Option<u32>,
    unit: Option<Unit>,
    symbol: Symbol,
    no_unit_name: bool,
    no_rounded_mark: bool,
    step_down: bool,
}

impl Format {
    pub fn new() -> Format {
        Format::default()
    }

    pub fn style(self, style: Style) -> Format {
        Format { style: Some(style), ..self }
    }

    /// How many decimals to show. If that changes the value, the result starts with `~`. Halves
    /// round away from zero. An amount that would be cut to zero keeps two digits instead:
    /// `€0.0040 M` for 4,000 euros is `€0.004 M`, never `€0.00 M`.
    pub fn digits(self, digits: u32) -> Format {
        Format { digits: Some(digits), ..self }
    }

    /// The scale to write it in, whatever its size. The `digits` are then always shown.
    pub fn unit(self, unit: Unit) -> Format {
        Format { unit: Some(unit), ..self }
    }

    /// Another mark for the currency, such as "$" for US dollars. "" for none.
    pub fn symbol(self, symbol: &str) -> Format {
        let symbol = if symbol.is_empty() { Symbol::None } else { Symbol::Other(symbol.into()) };
        Format { symbol, ..self }
    }

    /// Leave the unit out, for a column whose header states it.
    pub fn without_unit_name(self) -> Format {
        Format { no_unit_name: true, ..self }
    }

    /// Leave `~` out.
    pub fn without_rounded_mark(self) -> Format {
        Format { no_rounded_mark: true, ..self }
    }

    /// Write an amount below a tenth of the unit in a smaller one.
    pub fn step_down(self) -> Format {
        Format { step_down: true, ..self }
    }

    /// The amount as text. An error if the settings do not fit each other or the amount.
    pub fn write(&self, amount: &Amount) -> Result<String, Error> {
        let percent = amount.kind == Kind::Percent;
        if let (true, Some(unit)) = (percent, self.unit.filter(|u| *u != Unit::ONE)) {
            let name = quoted(unit.name);
            return Err(Error::KindMismatch(format!("a percentage cannot be written in {name}")));
        }
        if self.unit.is_none() && (self.step_down || self.no_unit_name) {
            // The scale would differ from amount to amount, and nothing would say which it is.
            return Err(Error::Setting(
                "with no unit given there is no name to leave out and none to step down from"
                    .into(),
            ));
        }
        if self.step_down && self.no_unit_name {
            return Err(Error::Setting(
                "stepping down changes the unit, so its name cannot be left out".into(),
            ));
        }
        let style = self.style.unwrap_or_else(|| {
            let rupees = amount.currency.is_some_and(|c| c.as_str() == "INR");
            let indian = match self.unit {
                Some(unit) if matches!(unit.places, 5 | 7) => true,
                Some(unit) if unit.places >= 6 => false,
                _ => rupees,
            };
            if indian {
                Style::Indian
            } else {
                Style::International
            }
        });

        let mark = self.mark(amount)?;
        let mut rounded = amount.approximate;
        let mut shown = Vec::new();
        let ends = [&amount.low, &amount.high];
        let ends = &ends[..if amount.is_range() { 2 } else { 1 }];
        // Both ends of a range in the smaller one's scale: "₹1 to ₹1 lakh" could mean 1 lakh twice.
        let smallest = amount.low.abs().min(amount.high.abs());
        let (places, name) = match self.unit {
            _ if percent => (0, "%".to_string()),
            Some(mut unit) => {
                if self.step_down && !smallest.is_zero() {
                    unit = unit.smaller(&smallest);
                }
                let bare = unit == Unit::ONE || self.no_unit_name;
                (unit.places, if bare { String::new() } else { format!(" {}", unit.name) })
            }
            None => {
                let steps = match style {
                    Style::Indian => [step(12, " lakh Cr"), step(7, " Cr"), step(5, " lakh")],
                    Style::International => {
                        [step(12, " trillion"), step(9, " billion"), step(6, " million")]
                    }
                };
                let fits = steps.into_iter().find(|s| smallest >= Decimal::ten_to(s.0));
                let (places, name) = fits.unwrap_or((0, ""));
                (places, name.to_string())
            }
        };
        for value in ends {
            let mut size = value.abs().shift(-places);
            let mut text = size.to_string();
            if let Some(digits) = self.digits {
                let mut cut = size.round_to(-(digits.min(1_000) as i32));
                if cut.is_zero() && !size.is_zero() {
                    // Two digits, without the zeros at their end.
                    cut = size.round_to(size.adjusted() - 1).shift(1).shift(-1);
                }
                rounded |= cut != size;
                size = cut.shift(0);
                text = if self.unit.is_none() { size.to_string() } else { cut.to_string() };
            }
            let mut number = group(&text, style);
            let decimals = number.split_once('.').map_or(0, |(_, f)| f.len());
            let mut word = name.as_str();
            if self.unit.is_none() {
                if word == " Cr" && number.contains(',') && decimals == 2 {
                    word = " crore"; // 12,345.25 Cr could be a bank credit
                }
                if word.is_empty() && decimals == 3 {
                    number.push('0'); // 1.234 could be 1234 to a European reader
                }
            }
            let sign = if value.is_negative() && !size.is_zero() { "-" } else { "" };
            shown.push(format!("{sign}{mark}{number}{word}"));
        }
        let about = if rounded && !self.no_rounded_mark { "~" } else { "" };
        let basis = match amount.basis {
            Basis::Unspecified => String::new(),
            basis => format!(" {}", basis.as_str()),
        };
        // Norwegian or Danish, and "kr" could be Swedish too.
        let open = amount.currency.is_none() && amount.currency_options == NOK_DKK;
        let kroner = if open && self.symbol == Symbol::Usual { " kroner" } else { "" };
        Ok(format!("{about}{}{kroner}{basis}", shown.join(" to ")))
    }

    fn mark(&self, amount: &Amount) -> Result<String, Error> {
        let own = amount.currencies();
        match &self.symbol {
            Symbol::None => Ok(String::new()),
            Symbol::Other(symbol) => {
                let meant = currency_of(symbol.trim());
                if own.is_empty() || !own.iter().all(|c| meant.contains(c)) {
                    let own = if own.is_empty() { "no currency".into() } else { joined(own, ", ") };
                    return Err(Error::Setting(format!(
                        "{} is not a mark for {own}",
                        quoted(symbol)
                    )));
                }
                Ok(symbol.clone())
            }
            Symbol::Usual => Ok(match amount.currency {
                Some(code) => mark_of(code).map_or_else(|| format!("{code} "), String::from),
                None => match &amount.currency_options[..] {
                    open if open == DOLLARS => "$",
                    open if open == RUPEES => "Rs ",
                    open if open == YEN => "¥",
                    open if open == KRONER => "kr ",
                    _ => "",
                }
                .into(),
            }),
        }
    }
}

/// How a currency is written. `$` alone would not read back as USD.
fn mark_of(code: Currency) -> Option<&'static str> {
    match code.as_str() {
        "INR" => Some("₹"),
        "USD" => Some("US$"),
        "EUR" => Some("€"),
        "GBP" => Some("£"),
        _ => None,
    }
}

/// Which amount of a column its unit is to fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    #[default]
    Largest,
    /// The middle one, for a column with one row that is far larger than the rest.
    Middle,
}

/// One unit for a whole column, to pass to [`Format::unit`].
///
/// The largest of T, B and M that fits, or of Cr and L in the Indian style, and "one" if the
/// numbers read well in full. Without `style`, it is Indian if every amount is in Indian rupees.
/// Signs do not count. `full_names` gives "million" and "crore" instead of "M" and "Cr".
///
/// ```
/// use amount_wrangler::{choose_unit, parse_amount, Fit};
/// let column = ["$2.5M", "$48,000", "$310,000"].map(|text| parse_amount(text).unwrap());
/// assert_eq!(choose_unit(&column, None, Fit::Largest, false).unwrap().as_str(), "M");
/// ```
pub fn choose_unit(
    amounts: &[Amount],
    style: Option<Style>,
    fit: Fit,
    full_names: bool,
) -> Result<Unit, Error> {
    if amounts.iter().any(|a| a.kind == Kind::Percent) {
        return Err(Error::KindMismatch("a percentage has no unit such as million".into()));
    }
    let sizes: Vec<Decimal> = amounts.iter().map(|a| a.low.abs().max(a.high.abs())).collect();
    let rupees = amounts.iter().all(|a| a.currency.is_some_and(|c| c.as_str() == "INR"));
    let usual = if rupees { Style::Indian } else { Style::International };
    choose_unit_for(&sizes, style.unwrap_or(usual), fit, full_names)
}

/// [`choose_unit`] for plain numbers.
pub fn choose_unit_for(
    values: &[Decimal],
    style: Style,
    fit: Fit,
    full_names: bool,
) -> Result<Unit, Error> {
    let mut sizes: Vec<Decimal> = values.iter().map(Decimal::abs).collect();
    sizes.sort();
    // Of two middle values the smaller: its unit shows both.
    let size = match fit {
        Fit::Largest => sizes.last(),
        Fit::Middle => sizes.get(sizes.len().saturating_sub(1) / 2),
    };
    let Some(size) = size else { return Ok(Unit::ONE) };
    let ladder: &[&str] = match (style, full_names) {
        (Style::Indian, false) => &["Cr", "L"],
        (Style::Indian, true) => &["crore", "lakh"],
        (Style::International, false) => &["T", "B", "M"],
        (Style::International, true) => &["trillion", "billion", "million"],
    };
    for name in ladder {
        let unit = Unit::new(name)?;
        if *size >= Decimal::ten_to(unit.places) {
            return Ok(unit);
        }
    }
    Ok(Unit::ONE)
}

/// `(US$ M)`: the header of a column whose cells leave out the currency and the unit.
///
/// [`crate::detect_scale`] reads it back to the same scale and currency, except that "$" is open,
/// and that it does not take the 20 codes that are also words or names, such as `ALL` and `TOP`,
/// for a currency. A letter that would not be clear by itself is written out: `(in millions)`.
/// With no unit and no currency there is nothing to say, and the header is empty.
///
/// ```
/// use amount_wrangler::{format_header, Currency, Unit};
/// let millions = Unit::new("M").unwrap();
/// let dollars = Currency::new("USD").unwrap();
/// assert_eq!(format_header(millions, Some(dollars), None).unwrap(), "(US$ M)");
/// assert_eq!(format_header(millions, None, None).unwrap(), "(in millions)");
/// ```
pub fn format_header(
    unit: Unit,
    currency: Option<Currency>,
    symbol: Option<&str>,
) -> Result<String, Error> {
    let Some(code) = currency else {
        if symbol.is_some() {
            return Err(Error::Setting("a symbol needs its currency".into()));
        }
        let name = match unit.name {
            "one" => return Ok(String::new()),
            "K" => "thousands",
            "L" => "lakhs",
            "M" => "millions",
            "Cr" => "crores",
            "B" => "billions",
            "T" => "trillions",
            name => name,
        };
        return Ok(format!("(in {name})"));
    };
    let mark = match symbol {
        Some(symbol) if !currency_of(symbol.trim()).contains(&code) => {
            return Err(Error::Setting(format!("{} is not a mark for {code}", quoted(symbol))));
        }
        Some(symbol) => symbol.trim(),
        None => mark_of(code).unwrap_or(code.as_str()),
    };
    Ok(match unit.name {
        "one" => format!("({mark})"),
        "T" if KRONER.contains(&code) => format!("({mark} trillion)"), // thousands in the north
        name => format!("({mark} {name})"),
    })
}

fn group(number: &str, style: Style) -> String {
    let (whole, fraction) = number.split_at(number.find('.').unwrap_or(number.len()));
    let mut out = String::with_capacity(number.len() + 8);
    for (i, digit) in whole.char_indices() {
        let left = whole.len() - i;
        let comma = match style {
            Style::International => left % 3 == 0,
            Style::Indian => left == 3 || (left > 3 && left % 2 == 1),
        };
        if i > 0 && comma {
            out.push(',');
        }
        out.push(digit);
    }
    out + fraction
}
