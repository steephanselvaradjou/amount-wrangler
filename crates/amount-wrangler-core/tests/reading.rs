//! What a text and a header must not be taken for.

use std::time::{Duration, Instant};

use amount_wrangler::*;

/// The amounts of a text: what was taken in, and `value currency`, or `refused` or `unclear`.
fn found(text: &str) -> Vec<(String, String)> {
    let read = |f: &Found| match (f.amount(), f.reading.status) {
        (Some(a), _) => format!("{} {}", a.low, a.currency.as_ref().map_or("-", Currency::as_str)),
        (None, Status::Unclear) => "unclear".into(),
        (None, _) => "refused".into(),
    };
    find_amounts(text).iter().map(|f| (f.text.clone(), read(f))).collect()
}

fn check(text: &str, amounts: &[(&str, &str)]) {
    let expected: Vec<_> = amounts.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(found(text), expected, "{text}");
}

#[test]
fn dollars_of_a_country_stay_with_their_amount() {
    check("It was 5 million US$.", &[("5 million US$", "5000000 USD")]);
    check("paid 5 Mio. US$ in cash", &[("5 Mio. US$", "5000000 USD")]);
    check("500 US$ and 5 million HK$", &[("500 US$", "500 USD"), ("5 million HK$", "5000000 HKD")]);
    check("5 Millionen US-Dollar", &[("5 Millionen US-Dollar", "5000000 USD")]);
    check("USD$5 million", &[("USD$5 million", "5000000 USD")]);
    check("In 2025 US$ 5 million", &[("US$ 5 million", "5000000 USD")]);
    check(
        "US$5 million US$3 million",
        &[("US$5 million", "5000000 USD"), ("US$3 million", "3000000 USD")],
    );
    check("5 million US$ 2024", &[("5 million US$", "5000000 USD")]);
    check("3 mn US$ 664,780.07", &[("3 mn", "3000000 -"), ("US$ 664,780.07", "664780.07 USD")]);
    check("2 US$ .4", &[("US$ .4", "0.4 USD")]);
    // Dollars that are not known here are money all the same.
    for text in ["TT$5 million", "B$5 million", "Can$5 million", "5 million TT$"] {
        check(text, &[(text, "refused")]);
    }
}

#[test]
fn a_scale_after_a_hyphen_is_not_lost() {
    for (text, amount) in [
        ("a US$5-million deal", "US$5-million"),
        ("a €3-billion plan", "€3-billion"),
        ("a 10-million-euro fund", "10-million-euro"),
        ("a 5-percent stake", "5-percent"),
        ("the 5-Millionen-Euro-Projekt", "5-Millionen-Euro"),
    ] {
        check(text, &[(amount, "refused")]);
    }
    check("a $5-year plan", &[("$5", "5 -")]);
}

#[test]
fn a_dash_in_a_sentence_is_no_minus() {
    for text in [
        "Revenue – €5 million",
        "Net sales - €5 million",
        "Net sales (audited) - €5 million",
        "Fees:\n- €5 million for advice",
        "- €5 million for advice",
    ] {
        check(text, &[("€5 million", "5000000 EUR")]);
        let amount = &find_amounts(text)[0].reading;
        assert_eq!(amount.notes[0].code, NoteCode::DashBefore, "{text}");
        assert_eq!(amount.amount.as_ref().unwrap().confidence, 0.8);
    }
    check("Growth – 5%", &[("5%", "5 -")]);
    for (text, amount) in [
        ("- €5 million", "- €5 million"),
        ("a loss of -€5 million", "-€5 million"),
        ("Result: – €5 million", "– €5 million"),
        ("Tax\n- €5 million\n", "- €5 million"),
        ("fell to −€5 million", "−€5 million"),
    ] {
        check(text, &[(amount, "-5000000 EUR")]);
    }
    assert!(find_amounts("Dividend — €5 million")[0].reading.notes.is_empty());
}

#[test]
fn a_header_with_zeros_is_read_in_full_or_refused() {
    let places = |header: &str| detect_scale(header).map(|s| s.map_or(0, |s| s.places));
    for (header, expected) in [
        ("R'000", 3),
        ("R'000 000", 6),
        ("£'000 000", 6),
        ("US$ 000 000", 6),
        ("in '000 000", 6),
        ("€'000'000", 6),
        ("US$ 000 000 000", 9),
        ("in 1 000 000 $", 6),
        ("$000,000", 6),
        ("FY'00 ($)", 0),
        ("5 000 000 $", 0),
    ] {
        assert_eq!(places(header).unwrap(), expected, "{header}");
    }
    for header in [
        "₹ in '00",
        "£'00",
        "US$ (1,000)",
        "₹ (100)",
        "$ (add 000)",
        "£000m",
        "£'000m",
        "$ 1 000 000",
    ] {
        assert!(matches!(places(header), Err(Error::Ambiguous { .. })), "{header}");
    }
}

#[test]
fn a_long_text_is_searched_to_its_end() {
    let words = "word ".repeat(40_000);
    let text = format!("In millions of dollars². {words}It cost five million dollars.");
    let last = find_amounts(&text).pop().unwrap();
    assert_eq!(last.text, "five million dollars");
    assert_eq!(&text[last.start..last.end], last.text);

    let text = format!("²{words}{words}in millions. Sales were $510.");
    let notes = &find_amounts(&text)[0].reading.notes;
    assert!(notes.iter().any(|n| n.code == NoteCode::StatedUnit));
    // One that begins in one part and ends in the next.
    for shift in 0..30 {
        let text = format!("{}five million dollars", " ".repeat(3_985 + shift));
        assert_eq!(find_amounts(&text)[0].text, "five million dollars");
    }
}

#[test]
fn long_input_takes_no_longer_than_its_length() {
    let start = Instant::now();
    find_amounts(&"five million cost $5. ".repeat(20_000));
    let amounts: Vec<Amount> = (0..20_000)
        .map(|i| Amount {
            notes: vec![Note::new(NoteCode::Other, format!("row {i}"))],
            ..Amount::of(i, None)
        })
        .collect();
    assert_eq!(total(&amounts, Unstated::Assume).unwrap().notes.len(), 20_000);
    let row = "\u{a0}stock - ".repeat(54);
    for i in 0..20 {
        let _ = Reader::new().header("(US$ in millions)").row(&format!("{row}{i}")).read("5");
    }
    assert!(start.elapsed() < Duration::from_secs(30), "{:?}", start.elapsed());
}

#[test]
fn numbers_print_as_those_of_rust_do() {
    let n: Decimal = "1234.5".parse().unwrap();
    assert_eq!(
        format!("{n:.2}|{n:.0}|{n:>8}|{n:08}|{n:+}"),
        "1234.50|1235|  1234.5|001234.5|+1234.5"
    );
    let small: Decimal = "-0.004".parse().unwrap();
    assert_eq!(format!("{small:.2}"), "0.00");
    let amount = parse_amount("US$1234.567").unwrap();
    assert_eq!(format!("{amount:.2}"), "~US$1,234.57");
    assert_eq!(format!("{amount:>16.2}|"), "    ~US$1,234.57|");
}

#[test]
fn settings_out_of_reach_are_refused() {
    let reader = |places| Reader::new().scale(Scale::new(places, None));
    assert!(reader(u32::MAX).read("5").is_err());
    assert_eq!(reader(6).read("5").unwrap().low, 5_000_000.into());
    let euro = Amount::of("1234.5".parse::<Decimal>().unwrap(), Currency::new("EUR").ok());
    assert!(Format::new().digits(u32::MAX).write(&euro).unwrap().starts_with("€1,234.500"));
    assert_eq!(Decimal::from(i128::MIN).to_i128(), Some(i128::MIN));
    assert_eq!(Decimal::from(i128::MIN).negated().to_i128(), None);
}

#[test]
fn kroner_read_back_as_kroner() {
    for text in ["5 million kroner", "5 to 6 million kroner", "-5 kroner", "5 million kroner net"] {
        let amount = parse_amount(text).unwrap();
        assert_eq!(parse_amount(&amount.to_string()).unwrap(), amount, "{amount}");
    }
}
