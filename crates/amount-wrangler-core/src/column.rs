//! A column of a table and its header, to exact values and a list of what was not read.

use std::collections::HashMap;

use crate::decimal::Decimal;
use crate::error::Error;
use crate::header::detect_scale;
use crate::note::{Note, NoteCode};
use crate::numbers::DecimalMark;
use crate::parse::{Diagnostic, Reader, Status};
use crate::pattern::certain;
use crate::rows::{self, ASSUMED_MONEY};
use crate::text::{is_space, quoted};
use crate::types::{names, narrow, Amount, Basis, Kind, Scale, Unstated};
use crate::vocab::{tidy, Currency};

/// One cell of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cell<'a> {
    /// Nothing at all. Text such as `-` or `nil` is blank too, and is recognised as such.
    Empty,
    Text(&'a str),
    /// A number the program already had, as text: `48213.6`. Its dot is the decimal point,
    /// whatever the text around it uses.
    Number(&'a str),
}

/// Why a cell is worth a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IssueKind {
    /// Not read: it has more than one sensible reading.
    Unclear,
    /// Not read: it is not one amount.
    Refused,
    /// Read, but not one value.
    Range,
    /// Read, see the reason.
    Assumed,
}

impl IssueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            IssueKind::Unclear => "unclear",
            IssueKind::Refused => "refused",
            IssueKind::Range => "range",
            IssueKind::Assumed => "assumed",
        }
    }
}

/// A cell to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Issue {
    /// Its place in the column, from 0.
    pub row: usize,
    pub kind: IssueKind,
    pub reason: String,
}

/// What [`Reader::read_column`] found.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ColumnReading {
    /// One for each cell, None where nothing was read.
    pub amounts: Vec<Option<Amount>>,
    pub issues: Vec<Issue>,
    /// What holds for the whole column.
    pub notes: Vec<Note>,
    /// How many cells were empty, or a dash, or "nil".
    pub blank: usize,
    /// The scale the header stated.
    pub scale: Option<Scale>,
}

impl ColumnReading {
    /// How many cells hold something that was not read.
    pub fn unread(&self) -> usize {
        let unread = |i: &&Issue| matches!(i.kind, IssueKind::Unclear | IssueKind::Refused);
        self.issues.iter().filter(unread).count()
    }

    /// The currencies that every amount can be, or an error if the cells do not all mean the same
    /// kind of thing. One currency means that all are in it, and none that no cell states any.
    pub fn currencies(&self, unstated: Unstated) -> Result<Vec<Currency>, Error> {
        one_meaning(&self.amounts, |row| row.to_string(), unstated)
    }

    /// One number for each cell, None where there is no single value. An error if the cells do
    /// not all mean the same kind of thing: a column of numbers has nowhere to say that one of
    /// them is in dollars.
    pub fn values(&self, unstated: Unstated) -> Result<Vec<Option<Decimal>>, Error> {
        self.currencies(unstated)?;
        let value = |a: &Option<Amount>| a.as_ref().and_then(|a| a.value().ok().cloned());
        Ok(self.amounts.iter().map(value).collect())
    }
}

/// The currencies that every amount in a column can be.
///
/// The rules of adding for many amounts at once: an error, naming the rows, where adding them
/// would be one. Ranges are allowed, since nothing is added. `name` is what a row is called.
pub fn one_meaning(
    amounts: &[Option<Amount>],
    name: impl Fn(usize) -> String,
    unstated: Unstated,
) -> Result<Vec<Currency>, Error> {
    let all: Vec<(usize, &Amount)> =
        amounts.iter().enumerate().filter_map(|(i, a)| Some((i, a.as_ref()?))).collect();
    let list = |rows: &[usize]| {
        let shown: Vec<String> = rows.iter().take(3).map(|&i| name(i)).collect();
        let more = rows.len().saturating_sub(3);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        shown.join(", ") + &more
    };
    let rows = |test: &dyn Fn(&Amount) -> bool| -> Vec<usize> {
        all.iter().filter(|(_, a)| test(a)).map(|(i, _)| *i).collect()
    };
    let percent = rows(&|a| a.kind == Kind::Percent);
    if !percent.is_empty() && percent.len() < all.len() {
        let percent = list(&percent);
        return Err(Error::KindMismatch(format!("percentages (rows {percent}) among amounts")));
    }
    let mut shared: Vec<Currency> = Vec::new();
    let mut basis = Basis::Unspecified;
    let (mut first_currency, mut first_basis) = (None, None);
    for (i, amount) in &all {
        let mine = amount.currencies();
        let met = narrow(&shared, mine);
        if !shared.is_empty() && !mine.is_empty() && met.is_empty() {
            return Err(Error::CurrencyMismatch(format!(
                "row {} is in {} and row {} in {}",
                name(first_currency.unwrap_or(0)),
                names(&shared),
                name(*i),
                names(mine)
            )));
        }
        shared = met;
        if !mine.is_empty() {
            first_currency.get_or_insert(*i);
        }
        if amount.basis != Basis::Unspecified {
            if basis != Basis::Unspecified && basis != amount.basis {
                return Err(Error::BasisMismatch(format!(
                    "row {} and row {}: one is gross and the other net",
                    name(first_basis.unwrap_or(0)),
                    name(*i)
                )));
            }
            basis = amount.basis;
            first_basis.get_or_insert(*i);
        }
    }
    if unstated == Unstated::Refuse {
        let missing = rows(&|a| a.currencies().is_empty());
        if !shared.is_empty() && !missing.is_empty() {
            let missing = list(&missing);
            return Err(Error::CurrencyMismatch(format!(
                "strict mode: no currency in rows {missing}"
            )));
        }
        let missing = rows(&|a| a.basis == Basis::Unspecified);
        if basis != Basis::Unspecified && !missing.is_empty() {
            let missing = list(&missing);
            return Err(Error::BasisMismatch(format!(
                "strict mode: neither gross nor net in rows {missing}"
            )));
        }
    }
    Ok(shared)
}

/// What tables print where there is no figure. Not read as 0: some mean "none", some "not known".
pub fn is_blank(text: &str) -> bool {
    matches!(
        tidy(text).to_lowercase().as_str(),
        "" | "-" | "--" | "(-)" | "nil" | "na" | "n/a" | "n.a." | "n.a" | "nan" | "none" | "null"
    )
}

impl Reader {
    /// Read every cell of a column.
    ///
    /// `name` is the column's own. It is the header if this reader has none, and must not
    /// contradict one that it has. `rows` are the names of the rows, for headers with exceptions
    /// such as "except per share data": as many as there are cells, or none at all.
    ///
    /// It is an error if the header is unclear, or states another scale than the name does.
    ///
    /// ```
    /// use amount_wrangler::{Cell, Reader, Unstated};
    /// let cells = ["391,035", "-", "6.08"].map(Cell::Text);
    /// let rows = [Some("Net sales"), Some("Other"), Some("Diluted EPS")];
    /// let column = Reader::new()
    ///     .header("(US$ in millions, except per share data)")
    ///     .read_column(Some("2024"), &cells, &rows)
    ///     .unwrap();
    /// let values = column.values(Unstated::Assume).unwrap();
    /// assert_eq!(values[0].as_ref().unwrap().to_string(), "391035000000");
    /// assert_eq!(values[1], None);
    /// assert_eq!(values[2].as_ref().unwrap().to_string(), "6.08");
    /// assert_eq!((column.blank, column.unread()), (1, 0));
    /// ```
    pub fn read_column(
        &self,
        name: Option<&str>,
        cells: &[Cell],
        rows: &[Option<&str>],
    ) -> Result<ColumnReading, Error> {
        certain(|| self.read_cells(name, cells, rows))
            .unwrap_or_else(|| Err(Error::too_involved(name.unwrap_or("the column"))))
    }

    fn read_cells(
        &self,
        name: Option<&str>,
        cells: &[Cell],
        rows: &[Option<&str>],
    ) -> Result<ColumnReading, Error> {
        if !rows.is_empty() && rows.len() != cells.len() {
            return Err(Error::Setting(format!("{} labels for {} cells", rows.len(), cells.len())));
        }
        let scale = self.column_scale(name)?;
        let mut plain = self.clone().with_scale(scale.clone());
        if let (Some(name), true) = (name, self.has_header()) {
            plain = plain.under_column(name);
        }
        let number = plain.clone().decimal_mark(DecimalMark::Dot);
        // Rows and texts repeat themselves, so nothing is worked out twice.
        let mut readers: HashMap<(bool, Option<&str>), Reader> = HashMap::new();
        let mut seen: HashMap<(Cell, Option<&str>), Diagnostic> = HashMap::new();
        let mut found: Vec<Option<Diagnostic>> = Vec::with_capacity(cells.len());
        let mut printed = 0;
        for (i, cell) in cells.iter().enumerate() {
            let (text, is_number) = match cell {
                Cell::Empty => {
                    found.push(None);
                    continue;
                }
                Cell::Text(text) if is_blank(text) => {
                    printed += usize::from(!text.trim_matches(is_space).is_empty());
                    found.push(None);
                    continue;
                }
                Cell::Text(text) => (*text, false),
                Cell::Number(text) => (*text, true),
            };
            let row = rows.get(i).copied().flatten();
            let reading = seen.entry((*cell, row)).or_insert_with(|| {
                let reader = readers.entry((is_number, row)).or_insert_with(|| {
                    let reader = if is_number { &number } else { &plain };
                    row.map_or_else(|| reader.clone(), |row| reader.row(row))
                });
                reader.diagnose(text)
            });
            found.push(Some(reading.clone()));
        }
        Ok(summary(name, scale, found, printed))
    }

    fn column_scale(&self, name: Option<&str>) -> Result<Option<Scale>, Error> {
        let Some(scale) = self.given_scale()? else {
            return name.map_or(Ok(None), detect_scale);
        };
        let Some(name) = name else { return Ok(Some(scale)) };
        let said = || {
            if scale.text.is_empty() {
                format!("a multiplier of {}", Decimal::ten_to(scale.places as i32))
            } else {
                quoted(&scale.text)
            }
        };
        if scale.places > 0 && rows::column(name) == rows::Column::Other {
            return Err(Error::ambiguous(format!(
                "the column is named {}, which is not an amount of money: the scale in {} may not \
                 reach it. Read it without the header",
                quoted(name),
                said()
            )));
        }
        // If the name is unclear, the header is there to settle it.
        if let Ok(Some(own)) = detect_scale(name) {
            let (mine, theirs) = (own.currencies(), scale.currencies());
            let differ = !mine.is_empty() && !theirs.is_empty() && narrow(mine, theirs).is_empty();
            if own.places != scale.places || differ {
                return Err(Error::ambiguous(format!(
                    "the column is named {} but its header says {}: rename it, or pass the header \
                     that is right for this column",
                    quoted(name),
                    said()
                )));
            }
        }
        Ok(Some(scale))
    }
}

fn cells_of(count: usize) -> String {
    if count == 1 {
        "1 cell".into()
    } else {
        format!("{count} cells")
    }
}

/// The notes that hold for the column, and the cells to look at.
fn summary(
    name: Option<&str>,
    scale: Option<Scale>,
    found: Vec<Option<Diagnostic>>,
    printed: usize,
) -> ColumnReading {
    let read: Vec<&Diagnostic> = found.iter().flatten().filter(|d| d.amount.is_some()).collect();
    // How many cells have each note, in the order in which they come.
    let mut order: Vec<&Note> = Vec::new();
    let mut counts: HashMap<&Note, usize> = HashMap::new();
    for reading in &read {
        for (i, note) in reading.notes.iter().enumerate() {
            if !reading.notes[..i].contains(note) {
                *counts.entry(note).or_insert_with(|| {
                    order.push(note);
                    0
                }) += 1;
            }
        }
    }
    let is_common = |note: &Note| counts.get(note) == Some(&read.len());
    // A third of the rows can be like this, so they are named once and not listed as issues.
    let is_guess = |note: &Note| note.code == NoteCode::AssumedMoney;

    let mut notes: Vec<Note> = Vec::new();
    if scale.is_none() {
        let none = match name {
            Some(name) => format!("{} states no scale or currency", quoted(name)),
            None => "nothing states a scale or currency".into(),
        };
        notes.push(Note::new(NoteCode::NoScale, format!("{none}: numbers are taken as written")));
    }
    notes.extend(order.iter().filter(|n| is_common(n) && !is_guess(n)).map(|n| (*n).clone()));
    if printed > 0 {
        let cells = cells_of(printed);
        notes.push(Note::new(
            NoteCode::LeftEmpty,
            format!("left empty, not read as 0: a dash, 'nil' or the like in {cells}"),
        ));
    }
    let money = read.iter().filter_map(|d| d.amount.as_ref()).filter(|a| a.kind == Kind::Amount);
    let stated: Vec<bool> = money.map(|a| !a.currencies().is_empty()).collect();
    let unstated = stated.iter().filter(|s| !**s).count();
    if 0 < unstated && unstated < stated.len() {
        let cells = cells_of(unstated);
        notes.push(Note::new(
            NoteCode::CurrencyMissing,
            format!("no currency stated in {cells}, though the others state one"),
        ));
    }
    let guesses: Vec<&str> = order
        .iter()
        .filter(|n| is_guess(n))
        .map(|n| n.text.strip_suffix(ASSUMED_MONEY).unwrap_or("").trim())
        .collect();
    if !guesses.is_empty() {
        let more = guesses.len().saturating_sub(5);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        let named = guesses[..guesses.len().min(5)].join(", ");
        notes.push(Note::new(
            NoteCode::AssumedMoney,
            format!("taken to be amounts of money, as the header says: {named}{more}"),
        ));
    }

    let mut issues = Vec::new();
    for (row, reading) in found.iter().enumerate() {
        let Some(reading) = reading else { continue };
        let own = reading.notes.iter().filter(|n| !is_common(n) && !is_guess(n));
        let own: Vec<&str> = own.map(|n| n.text.as_str()).collect();
        let (kind, reason) = match &reading.amount {
            None if reading.status == Status::Unclear => {
                (IssueKind::Unclear, reading.reason.clone())
            }
            None => (IssueKind::Refused, reading.reason.clone()),
            Some(amount) if amount.is_range() => {
                let mut all = vec!["a range has no single value"];
                all.extend(own);
                (IssueKind::Range, all.join("; "))
            }
            Some(amount) if !own.is_empty() && amount.confidence < 1.0 => {
                (IssueKind::Assumed, own.join("; "))
            }
            Some(_) => continue,
        };
        issues.push(Issue { row, kind, reason });
    }
    ColumnReading {
        blank: found.iter().filter(|d| d.is_none()).count(),
        amounts: found.into_iter().map(|d| d.and_then(|d| d.amount)).collect(),
        issues,
        notes,
        scale,
    }
}
