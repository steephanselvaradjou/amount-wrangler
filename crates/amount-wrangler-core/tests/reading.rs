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
    find_amounts(&"it fell - €5 million - in a line without dollars ".repeat(8_000));
    find_amounts(&"5 Mio. Euro, ".repeat(20_000));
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
    // Without optimisation it takes 20 seconds alone, and 50 beside other work.
    assert!(start.elapsed() < Duration::from_secs(150), "{:?}", start.elapsed());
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

/// What `find_amounts` reads in a text with one amount: its value, and the codes of its notes.
fn one(text: &str) -> (String, Vec<&'static str>) {
    let found = find_amounts(text);
    assert_eq!(found.len(), 1, "{text}");
    let Some(amount) = found[0].amount() else {
        return (found[0].reading.status.as_str().into(), Vec::new());
    };
    (amount.low.to_string(), amount.notes.iter().map(|n| n.code.as_str()).collect())
}

#[test]
fn a_minus_in_words_is_not_lost() {
    for text in [
        "EBITDA was negative €5 million.",
        "minus €5 million",
        "EBITDA-minus €5 million",
        "a negative €5 million impact",
        "(negative) €5 million",
        "about minus €5 million",
        "minus about €5 million",
        "EBITDA was €5 million negative.",
        "€5 million (negative)",
        "moins 5 millions d'euros",
        "meno 5 milioni di euro",
        "in 2023 minus €5 million",
    ] {
        assert_eq!(one(text), ("-5000000".into(), vec!["minus_in_words"]), "{text}");
    }
    assert_eq!(one("a non-negative €5 million"), ("5000000".into(), vec![]));
    for text in ["plus or minus 5%", "±5%", "+/- 5%", "+/-5%", "minus -5%"] {
        assert_eq!(one(text).0, "unclear", "{text}");
    }
    assert_eq!(one("negative €5 to €7 million").0, "refused");
    let subtraction = find_amounts("€10 million minus €3 million");
    assert_eq!(subtraction[1].reading.readings, ["-3000000", "3000000"]);

    let source = [parse_amount("€5 million").unwrap()];
    let checked = check_text("EBITDA was negative €5 million.", &source);
    assert_eq!(checked[0].status, Support::Unclear);
    assert_eq!(checked[0].notes[0].code, NoteCode::OtherSign);
}

#[test]
fn a_loss_in_words_gets_a_note() {
    for text in [
        "a loss of €5 million",
        "Net loss for the year was €5 million",
        "Losses widened to €5 million",
        "a loss of (€5 million)",
        "a €5 million operating loss",
        "€5 million in losses",
        "€5 million (loss)",
        "a negative impact of €5 million",
        "a €5 million negative impact",
        "a deficit of €5 million",
        "ein Verlust von 5 Mio. €",
        "une perte de 5 millions d'euros",
        "una pérdida de 5 millones de euros",
        "una perdita di 5 milioni di euro",
        "een verlies van 5 miljoen euro",
    ] {
        assert_eq!(one(text), ("5000000".into(), vec!["loss_in_words"]), "{text}");
    }
    for text in [
        "a profit of €5 million",
        "€5 million loss allowance",
        "The loss was covered. Revenue was €5 million",
        "a glossary for €5 million",
    ] {
        assert_eq!(one(text), ("5000000".into(), vec![]), "{text}");
    }
    // It has its minus already.
    assert_eq!(one("a loss of -€5 million"), ("-5000000".into(), vec![]));
}

/// Which of the amounts in a sentence are said to be losses, as "1" and "0".
#[test]
fn a_loss_that_moves_gets_its_note_too() {
    for (text, losses) in [
        ("Our net loss has since risen to $5 million", "1"),
        ("The group posted a pre-tax loss of £5m, wider than the £4m a year earlier", "11"),
        ("Net loss (in 2024) was €5 million", "1"),
        ("The deficit is expected to reach €5 million", "1"),
        ("Net loss decreased $4 million, or 44%, to $5 million", "001"),
        ("The company lost a €5 million contract", "0"),
        ("Consolidated net loss came to $5 million, versus a loss of $9 million", "11"),
        ("Net loss increased by $4 million, or 80%, to $9 million from $5 million", "0011"),
        ("Net loss widened 80% year over year to $9 million", "01"),
        ("GAAP net loss was $5 million, compared to GAAP net loss of $9 million", "11"),
        ("The quarterly loss shrank to £5m from £9m", "11"),
        ("Losses are forecast to fall to £5m next year", "1"),
        ("Segment loss was $5 million for the third quarter, a decrease of $4 million from the prior year", "10"),
        ("Net loss per share was $0.12, compared with $0.20", "11"),
        ("The fund lost 5% in March, after losing 3% in February", "11"),
        ("Loss from operations increased from $5 million for fiscal 2023 to $9 million for fiscal 2024", "11"),
        ("We expect a net loss of between $5 million and $9 million", "1"),
        ("Net loss in the first half amounted to €5 million (H1 2023: €9 million)", "11"),
        ("It booked a €5 million loss on the sale, against a €9 million gain a year ago", "10"),
        ("Sales grew 5% to €9 million, and the net loss was cut to €5 million", "001"),
        ("Net loss improved, and gross margin rose to 5%", "0"),
        ("The loss-making unit was sold for €5 million", "0"),
        ("Impairment losses were nil and revenue reached €5 million", "0"),
        ("Bad debts fell to €5 million", "0"),
        ("Insurance paid €5 million after the loss of a ship", "0"),
        ("Net loss was flat at €5 million", "1"),
        ("Net loss stood at €5 million, broadly unchanged from €5.1 million", "11"),
        ("There was no loss. Cash totalled €5 million", "0"),
        ("Net loss widened to €5 million", "1"),
        ("Net loss rose to €5 million", "1"),
        ("Net loss fell to €5 million", "1"),
        ("Net loss increased to €5 million", "1"),
        ("Net loss improved to €5 million", "1"),
        ("Net loss for the year declined sharply to €5 million", "1"),
        ("Net loss was reduced to €5 million", "1"),
        ("Net loss has nearly doubled to €5 million", "1"),
        ("Net loss more than doubled to €5 million", "1"),
        ("Net loss increased year-on-year to €5 million", "1"),
        ("Net loss attributable to ordinary shareholders of the parent increased significantly to €5 million", "1"),
        ("The company narrowed its net loss to €5 million", "1"),
        ("It cut losses to about €5 million", "1"),
        ("A loss of around €5 million", "1"),
        ("a loss of more than €5 million", "1"),
        ("Net loss narrowed from €9 million to €5 million", "11"),
        ("Net loss widened from €5 million in 2023 to €9 million in 2024", "11"),
        ("Net loss widened to €9 million from €5 million", "11"),
        ("Net loss of €5 million, compared with €9 million", "11"),
        ("Net loss of €5 million, compared with a loss of €9 million", "11"),
        ("Net loss of €5 million for the year ended 31 December 2024, compared with €9 million in 2023", "11"),
        ("Net loss was €5 million versus €9 million a year earlier", "11"),
        ("Net loss was €5 million (2023: €9 million)", "11"),
        ("Net loss was €5 million (prior year: €9 million)", "11"),
        ("Net loss of €5 million, down from €9 million", "11"),
        ("Net loss of €5 million against €9 million last year", "11"),
        ("Net loss narrowed by €4 million to €5 million", "01"),
        ("Net loss narrowed by 20% to €5 million", "01"),
        ("Net loss narrowed 20% to €5 million", "01"),
        ("Net loss widened by 20% from €5 million to €6 million", "011"),
        ("Net loss of €5 million, up 20% from €4 million", "101"),
        ("Net loss was up 5% to €5 million", "01"),
        ("Net losses of €5 million and €9 million in 2024 and 2023, respectively", "11"),
        ("We incurred net losses of $5 million and $9 million for the years ended 2024 and 2023", "11"),
        ("Loss of $6 million (€5 million)", "11"),
        ("Negative EBITDA rose to €5 million", "1"),
        ("Negative free cash flow of €5 million, compared with €9 million", "11"),
        ("The deficit shrank to €5 million from €9 million", "11"),
        ("Operating loss grew to €5 million", "1"),
        ("EBITDA loss fell to €5 million", "1"),
        ("Verlust stieg auf 5 Mio. €", "1"),
        ("Der Verlust sank von 9 Mio. € auf 5 Mio. €", "11"),
        ("La perte s'est creusée à 5 millions d'euros", "1"),
        ("Una pérdida de 5 millones de euros, frente a 9 millones de euros", "11"),
        ("Profit of €5 million, compared with a loss of €9 million", "01"),
        ("Swung to a profit of €5 million from a loss of €9 million", "01"),
        ("Losses at the unit reached €5 million", "1"),
        ("Net loss totalled €5 million", "1"),
        ("Net loss of €5 million, compared with a profit of €9 million", "10"),
        ("Net loss of €5 million, compared with €9 million profit", "10"),
        ("Net loss of €5 million and €9 million in cash", "10"),
        ("Net loss of €5 million on revenue of €9 million", "10"),
        ("Net loss of €5 million. Revenue rose from €7 million to €9 million", "100"),
        ("Net loss of €5 million, or 5% of sales", "10"),
        ("Net loss of €5 million, while revenue rose to €9 million", "10"),
        ("Net loss of €5 million due to €9 million in charges", "10"),
        ("Net loss of €5 million, up 20%", "10"),
        ("Net loss of €5 million including €9 million of write-downs", "10"),
        ("Net loss of €5 million after €9 million in charges", "10"),
        ("After last year's loss, revenue was €5 million", "0"),
        ("The loss for the year as revenue fell to €5 million", "0"),
        ("Net loss widened by €5 million", "0"),
        ("Net loss narrowed €5 million", "0"),
        ("a profit that rose to €5 million", "0"),
        ("Loss turned into a profit of €5 million", "0"),
        ("Net loss of customers. Revenue rose to €5 million", "0"),
        ("The loss was covered. Revenue increased to €5 million", "0"),
        ("Revenue fell to €5 million", "0"),
        ("Despite the loss, cash grew to €5 million", "0"),
        ("stop-loss orders rose to €5 million", "0"),
        ("Strata fees of €5 million", "0"),
        ("The lost contract. Sales fell to €5 million", "0"),
        ("Loss absorbing capacity rose to €5 million", "0"),
        ("loss allowance increased to €5 million", "0"),
        ("Losses narrowed while sales rose to €5 million", "0"),
        ("Losses fell and revenue rose to €5 million", "0"),
        ("A negative outlook as sales fell to €5 million", "0"),
        ("The weight loss drug market grew to €5 million", "0"),
        ("Loss of market share. Revenue fell from €9 million to €5 million", "00"),
        ("job losses rose to 5%", "0"),
    ] {
        let said: String = find_amounts(text)
            .iter()
            .map(|f| f.reading.notes.iter().any(|n| n.code == NoteCode::LossInWords))
            .map(|loss| if loss { '1' } else { '0' })
            .collect();
        assert_eq!(said, losses, "{text}");
    }
    let sources = ["€9 million", "€5 million"].map(|s| parse_amount(s).unwrap());
    for checked in check_text("Net loss narrowed from €9 million to €5 million.", &sources) {
        assert_eq!(checked.status, Support::Assumed);
    }
}

#[test]
fn limits_are_named_wherever_they_stand() {
    for (text, limit) in [
        ("in excess of £5m", "in excess of"),
        ("north of £5m", "north of"),
        ("upwards of £5m", "upwards of"),
        ("as much as £5m", "as much as"),
        ("capped at £5m", "capped at"),
        ("au moins £5m", "au moins"),
        ("£5m at most", "at most"),
        ("£5m, at the most", "at the most"),
        ("£5m maximum", "maximum"),
        ("£5m (minimum)", "minimum"),
        ("£5m and up", "and up"),
        ("£5m-plus", "plus"),
        ("just shy of £5m", "shy of"),
        ("fell short of £5m", "short of"),
        ("a cap of £5m", "a cap of"),
        ("the annual ceiling of £5m", "the annual ceiling of"),
        ("mindestens £5m", "mindestens"),
        ("höchstens £5m", "höchstens"),
        ("plus de £5m", "plus de"),
        ("más de £5m", "más de"),
        ("fino a £5m", "fino a"),
        ("ao menos £5m", "ao menos"),
        ("ten minste £5m", "ten minste"),
        ("minst £5m", "minst"),
        ("co najmniej £5m", "co najmniej"),
        ("vähintään £5m", "vähintään"),
        ("£5m oder mehr", "oder mehr"),
        ("zwischen 3 und £5m", "zwischen 3 und"),
        ("entre 3 et £5m", "entre 3 et"),
    ] {
        let found = find_amounts(text);
        assert_eq!(found[0].limit, limit, "{text}");
        assert_eq!(one(text), ("5000000".into(), vec!["limit"]), "{text}");
    }
}

#[test]
fn approximations_are_marked() {
    for text in [
        "c. £5m",
        "c.£5m",
        "c£5m",
        "ca £5m",
        "some £5m",
        "close to £5m",
        "in the region of £5m",
        "£5m or so",
        "£5m or thereabouts",
        "£5m, give or take",
        "plus ou moins £5m",
        "rund £5m",
        "environ £5m",
        "alrededor de £5m",
        "circa £5m",
        "cerca de £5m",
        "ongeveer £5m",
        "około £5m",
        "noin £5m",
    ] {
        let found = find_amounts(text);
        assert!(found[0].amount().unwrap().approximate, "{text}");
        assert_eq!(found[0].text, "£5m", "{text}");
    }
    for text in ["c. £5m", "c£5m", "c.5%"] {
        assert!(parse_amount(text).unwrap().approximate, "{text}");
    }
    assert_eq!(one("c.5%").0, "5"); // and not 0.5%
    for text in ["c5", "C £5m", "c 5"] {
        assert!(parse_amount(text).is_err(), "{text}");
    }
    // "Fast" is "almost" in German, and "ok." is "about" in Polish.
    for (text, about) in [
        ("vitamin c 5%", false),
        ("a fast 5% rise", false),
        ("fast 5 Mio. €", true),
        ("It is ok. 5% of sales is enough", false),
        ("ok. 5 mln zł", true),
    ] {
        assert_eq!(find_amounts(text)[0].amount().unwrap().approximate, about, "{text}");
    }
    assert_eq!(find_amounts("a market cap of £5m")[0].limit, "");
}

/// How sure `12.5` in such a row is, under a header in millions of dollars. 0 if it is refused.
fn row(name: &str) -> f64 {
    let reader = Reader::new().header("(US$ in millions)").row(name);
    reader.read("12.5").map_or(0.0, |a| a.confidence)
}

#[test]
fn a_row_needs_more_than_one_word_of_money() {
    for name in [
        "Common stock outstanding",
        "Shares outstanding",
        "Net leasable area",
        "Total stores",
        "Total accounts",
        "Stock options outstanding",
        "Closing price",
        "Lease term",
        "Plant capacity",
        "Bluebirds",
        "Sales reps",
        "Paid clicks",
        "Tax inspectors",
        "Clicks from paid search",
    ] {
        assert_eq!(row(name), 0.8, "{name}");
    }
    for name in [
        "Sales (tonnes)",
        "Employee turnover",
        "Opening stock (MT)",
        "Exchange rates (USD/EUR)",
        "Power purchased (MWh)",
        "Land (acres)",
        "Gross floor area (sq. ft)",
    ] {
        assert_eq!(row(name), 0.0, "{name}");
    }
    for name in [
        "Revenue",
        "Book value",
        "Total",
        "Other, net",
        "Share capital",
        "Common stock",
        "Land and buildings",
        "Loans outstanding",
        "Advances from customers",
        "Due to employees",
        "Balance at December 31, 2024",
        "3.20% senior notes due 2029",
        "Purchase of treasury shares",
        "Effect of exchange rate changes on cash",
        "Income taxes (USD)",
        "Cash dividends declared",
        "Tax credit carryforwards",
        "Certificates of deposit",
        "Available-for-sale securities",
        "Selling, general and administrative expenses",
        "Turnover",
    ] {
        assert_eq!(row(name), 1.0, "{name}");
    }
}

#[test]
fn a_column_is_judged_by_its_name() {
    let read = |name: &str, rows: &[Option<&str>]| {
        let cells = [Cell::Text("12.5"), Cell::Text("13")];
        Reader::new().header("(US$ in millions)").read_column(Some(name), &cells, rows)
    };
    for name in [
        "Shares outstanding",
        "FY24 %",
        "2024 %",
        "Margin",
        "Notes",
        "Year",
        "Rank",
        "Headcount",
        "S. No.",
        "#",
    ] {
        assert!(read(name, &[]).is_err(), "{name}");
    }
    let sure = |name: &str, rows: &[Option<&str>]| {
        let column = read(name, rows).unwrap();
        let noted = column.notes.iter().any(|n| n.code == NoteCode::AssumedMoney);
        let confidence = column.amounts[0].as_ref().unwrap().confidence;
        assert_eq!(noted, confidence < 1.0, "{name}");
        !noted
    };
    for name in [
        "2025",
        "FY24",
        "Q1 2024",
        "Dec 31, 2024",
        "Three Months Ended June 30",
        "Current year",
        "Amount",
        "Net sales",
        "Group",
        "2024 (restated)",
        "US$m",
        "in US$ million",
        "",
    ] {
        assert!(sure(name, &[]), "{name}");
    }
    for name in ["Bluebirds", "Europe", "Change", "unit_price"] {
        assert!(!sure(name, &[]), "{name}");
    }
    // The rows say what it is.
    assert!(sure("Europe", &[Some("Revenue"), Some("Net income")]));
    // Without a header there is no scale to doubt.
    let cells = [Cell::Text("12.5")];
    assert!(Reader::new().read_column(Some("Rank"), &cells, &[]).is_ok());
}

#[test]
fn the_caller_says_whose_dollars_they_are() {
    let is = |reader: Reader, text: &str, code: &str| {
        let amount = reader.read(text).unwrap();
        assert_eq!(amount.currency, Some(Currency::new(code).unwrap()), "{text}");
        assert_eq!(amount.confidence, 1.0, "{text}");
    };
    let default = |code: &str| Reader::new().default_currency(Currency::new(code).unwrap());
    for code in ["CLP", "COP", "ARS", "TTD", "CAD"] {
        is(default(code), "$5", code);
        is(default(code).header("($ in millions)"), "5", code);
        is(Reader::new().header(&format!("({code} in millions)")), "$5", code);
        is(Reader::new().header("($ in millions)"), &format!("{code} 5"), code);
    }
    is(default("CLP"), "US$5", "USD");
    assert_eq!(default("EUR").read("$5").unwrap().currency, None);
    assert_eq!(default("CLP").read("5 dollars").unwrap().currency, None);
    for (header, text) in
        [("(CLP in millions)", "US$5"), ("(EUR in millions)", "$5"), ("($ in millions)", "R$ 5")]
    {
        assert!(Reader::new().header(header).read(text).is_err());
    }
}

#[test]
fn a_number_at_the_limit_can_be_written_and_counted() {
    let tiny = "1".parse::<Decimal>().unwrap().moved(-999_998);
    let amount = Amount::of(tiny, None);
    assert_eq!(amount.to("million").unwrap().exponent(), -1_000_004);
    let unit = Unit::new("million").unwrap();
    assert!(Format::new().unit(unit).digits(2).write(&amount).is_ok());
}
