//! What has to hold for every amount and every text, tried on random ones.

use amount_wrangler::*;
use proptest::prelude::*;
use proptest::sample::select;

/// The parts of amounts, which make more sense and more trouble than random letters do.
const PARTS: [&str; 56] = [
    "$",
    "US$",
    "€",
    "£",
    "₹",
    "¥",
    "Rs.",
    "USD",
    "EUR",
    "TEUR",
    "Mio.",
    "Mrd.",
    "R$",
    "TT$",
    "-million",
    " - ",
    "kroner",
    "kr",
    "5",
    "1.234",
    "1,234",
    "1,00,000",
    "1 234",
    "50",
    "0",
    ".",
    ",",
    "-",
    "–",
    "(",
    ")",
    "~",
    "approx",
    "%",
    "bps",
    "million",
    "bn",
    "k",
    "M",
    "m",
    "crore",
    "Cr",
    "lakh",
    " ",
    " to ",
    " and ",
    "over ",
    "net",
    "gross",
    "per share",
    "in ",
    "except ",
    "'000",
    "²",
    "İ",
    "\u{a0}",
];

fn parts() -> impl Strategy<Value = String> {
    prop::collection::vec(select(PARTS.to_vec()), 0..10).prop_map(|parts| parts.concat())
}

fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![parts(), any::<String>()]
}

/// A number with up to three decimals, and where the point is.
fn number() -> impl Strategy<Value = Decimal> {
    (-10i64.pow(18)..10i64.pow(18), 0..4i32).prop_map(|(n, places)| Decimal::from(n).moved(-places))
}

fn money() -> impl Strategy<Value = Amount> {
    (number(), select(vec!["USD", "EUR", "GBP", "JPY", "SGD", "INR"]))
        .prop_map(|(n, code)| Amount::of(n, Some(Currency::new(code).unwrap())))
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(400) })]

    #[test]
    fn what_is_written_reads_back_the_same(amount in money(), indian: bool) {
        let style = if indian { Style::Indian } else { Style::International };
        let written = Format::new().style(style).write(&amount).unwrap();
        prop_assert_eq!(parse_amount(&written).unwrap(), amount, "{}", written);
    }

    #[test]
    fn rounding_is_marked(amount in money(), digits in 0u32..5) {
        let written = Format::new().digits(digits).write(&amount).unwrap();
        let back = parse_amount(&written).unwrap();
        prop_assert_eq!(back.approximate, back.low != amount.low, "{}", written);
    }

    #[test]
    fn adding_is_exact_in_any_order(a in number(), b in number(), c in number()) {
        let sum = |a: &Decimal, b: &Decimal| a.checked_add(b).unwrap();
        prop_assert_eq!(sum(&sum(&a, &b), &c), sum(&a, &sum(&c, &b)));
        prop_assert_eq!(sum(&sum(&a, &b), &b.negated()), a);
    }

    #[test]
    fn a_number_is_kept_as_text(n in number()) {
        prop_assert_eq!(n.to_string().parse::<Decimal>().unwrap(), n);
    }

    #[test]
    fn any_text_gives_an_answer_or_a_reason(text in any_text(), header in any_text(), row in any_text()) {
        for reader in [Reader::new(), Reader::new().header(&header).row(&row)] {
            match reader.read(&text) {
                Ok(amount) => {
                    prop_assert!(amount.low <= amount.high);
                    // Anything assumed or open lowers the confidence and has a note.
                    prop_assert!(amount.confidence == 1.0 || !amount.notes.is_empty());
                    prop_assert!(amount.confidence < 1.0 || amount.currency_options.is_empty());
                }
                Err(error) => prop_assert!(!error.to_string().is_empty()),
            }
            // The same text has the same answer every time.
            prop_assert_eq!(reader.read(&text), reader.read(&text));
        }
        if let Err(error) = detect_scale(&header) {
            prop_assert!(!error.to_string().is_empty());
        }
    }

    #[test]
    fn what_is_found_is_where_it_says(texts in prop::collection::vec(any_text(), 1..5)) {
        let text = texts.join(" ");
        let mut end = 0;
        for found in find_amounts(&text) {
            prop_assert!(end <= found.start && found.start < found.end);
            prop_assert_eq!(&text[found.start..found.end], &found.text);
            end = found.end;
        }
    }

    #[test]
    fn a_text_agrees_with_its_own_amounts(texts in prop::collection::vec(parts(), 1..4)) {
        let text = texts.join(". ");
        let amounts: Vec<Amount> = find_amounts(&text).into_iter().filter_map(|f| f.reading.amount).collect();
        for checked in check_text(&text, &amounts) {
            prop_assert_ne!(checked.status, Support::Missing, "{:?}", checked);
        }
    }
}
