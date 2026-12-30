//! What was assumed or left open: in words for people, and as a code for programs.

use std::fmt;

/// What a [`Note`] is about. The codes stay as they are, while the words may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NoteCode {
    /// The header leaves some rows out, and no row's name was given.
    ExceptionsNotChecked,
    /// The row's name states a scale of its own.
    RowScale,
    /// The row's name does not say that it holds money; the header does.
    AssumedMoney,
    /// The header's scale does not reach this row.
    LeftOut,
    /// `Cr` was read as a credit.
    ReadAsCredit,
    /// `Cr` was read as crore.
    ReadAsCrore,
    /// The header's scale is not for a percentage.
    PercentNotScaled,
    /// The amount's own scale was used, not the header's.
    OwnScale,
    /// No currency was written; the default one was used.
    DefaultCurrency,
    /// The mark stands for several currencies.
    OpenCurrency,
    /// The first number of a range was taken to share the second's scale.
    SharedScale,
    /// The text says that its amounts are in a unit; this one was read as it stands.
    StatedUnit,
    /// A letter was taken for a scale, though nothing says that this is money.
    LetterAsScale,
    /// A word such as "over" makes this a limit.
    Limit,
    /// What follows makes this a rate, such as "per share".
    Rate,
    /// It stands in brackets, which may make it negative.
    InBrackets,
    /// A dash before it was taken as part of the sentence, not as a minus.
    DashBefore,
    /// "Minus" or "negative" beside it was taken as its sign.
    MinusInWords,
    /// "Loss" or the like beside it may say that it is below zero.
    LossInWords,
    /// "Gross" or "net" before it was taken to be about it.
    BasisBefore,
    /// The scale at the end of a list was used.
    ScaleFromList,
    /// It was read as it stands, and not in the unit of the text.
    AsWritten,
    /// The unit of the text was used.
    UnitOfText,
    /// A currency that only one of two amounts states was used.
    CurrencyAssumed,
    /// Only one of two amounts says gross or net.
    BasisAssumed,
    /// Rounding moved the amount by more than 5%.
    Rounding,
    /// The ends of a range are two sources.
    TwoSources,
    /// No source has the figure.
    Missing,
    /// The figure could not be read.
    NotRead,
    /// The figure is a limit, and no source is exactly it.
    NotTheLimit,
    /// A source has the figure as net where it is gross, or the other way round.
    OtherBasis,
    /// A source has the figure with the other sign.
    OtherSign,
    /// Nothing states a scale or a currency for the column.
    NoScale,
    /// Cells with a dash or "nil" were left empty.
    LeftEmpty,
    /// Some cells of the column state a currency and others do not.
    CurrencyMissing,
    /// A note that did not come from this library.
    Other,
}

impl NoteCode {
    /// The code with this name.
    pub fn new(name: &str) -> Option<NoteCode> {
        NoteCode::ALL.iter().copied().find(|code| code.as_str() == name)
    }

    /// Every code there is.
    pub const ALL: &'static [NoteCode] = &[
        NoteCode::ExceptionsNotChecked,
        NoteCode::RowScale,
        NoteCode::AssumedMoney,
        NoteCode::LeftOut,
        NoteCode::ReadAsCredit,
        NoteCode::ReadAsCrore,
        NoteCode::PercentNotScaled,
        NoteCode::OwnScale,
        NoteCode::DefaultCurrency,
        NoteCode::OpenCurrency,
        NoteCode::SharedScale,
        NoteCode::StatedUnit,
        NoteCode::LetterAsScale,
        NoteCode::Limit,
        NoteCode::Rate,
        NoteCode::InBrackets,
        NoteCode::DashBefore,
        NoteCode::MinusInWords,
        NoteCode::LossInWords,
        NoteCode::BasisBefore,
        NoteCode::ScaleFromList,
        NoteCode::AsWritten,
        NoteCode::UnitOfText,
        NoteCode::CurrencyAssumed,
        NoteCode::BasisAssumed,
        NoteCode::Rounding,
        NoteCode::TwoSources,
        NoteCode::Missing,
        NoteCode::NotRead,
        NoteCode::NotTheLimit,
        NoteCode::OtherBasis,
        NoteCode::OtherSign,
        NoteCode::NoScale,
        NoteCode::LeftEmpty,
        NoteCode::CurrencyMissing,
        NoteCode::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            NoteCode::ExceptionsNotChecked => "exceptions_not_checked",
            NoteCode::RowScale => "row_scale",
            NoteCode::AssumedMoney => "assumed_money",
            NoteCode::LeftOut => "left_out",
            NoteCode::ReadAsCredit => "read_as_credit",
            NoteCode::ReadAsCrore => "read_as_crore",
            NoteCode::PercentNotScaled => "percent_not_scaled",
            NoteCode::OwnScale => "own_scale",
            NoteCode::DefaultCurrency => "default_currency",
            NoteCode::OpenCurrency => "open_currency",
            NoteCode::SharedScale => "shared_scale",
            NoteCode::StatedUnit => "stated_unit",
            NoteCode::LetterAsScale => "letter_as_scale",
            NoteCode::Limit => "limit",
            NoteCode::Rate => "rate",
            NoteCode::InBrackets => "in_brackets",
            NoteCode::DashBefore => "dash_before",
            NoteCode::MinusInWords => "minus_in_words",
            NoteCode::LossInWords => "loss_in_words",
            NoteCode::BasisBefore => "basis_before",
            NoteCode::ScaleFromList => "scale_from_list",
            NoteCode::AsWritten => "as_written",
            NoteCode::UnitOfText => "unit_of_text",
            NoteCode::CurrencyAssumed => "currency_assumed",
            NoteCode::BasisAssumed => "basis_assumed",
            NoteCode::Rounding => "rounding",
            NoteCode::TwoSources => "two_sources",
            NoteCode::Missing => "missing",
            NoteCode::NotRead => "not_read",
            NoteCode::NotTheLimit => "not_the_limit",
            NoteCode::OtherBasis => "other_basis",
            NoteCode::OtherSign => "other_sign",
            NoteCode::NoScale => "no_scale",
            NoteCode::LeftEmpty => "left_empty",
            NoteCode::CurrencyMissing => "currency_missing",
            NoteCode::Other => "other",
        }
    }
}

/// Something that was assumed or left open.
///
/// ```
/// use amount_wrangler::{parse_amount, NoteCode};
/// let amount = parse_amount("$5 million").unwrap();
/// assert_eq!(amount.notes[0].code, NoteCode::OpenCurrency);
/// assert!(amount.notes[0].text.starts_with("the currency is open: USD, AUD"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Note {
    pub code: NoteCode,
    pub text: String,
}

impl Note {
    pub fn new(code: NoteCode, text: impl Into<String>) -> Note {
        Note { code, text: text.into() }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.pad(&self.text)
    }
}
