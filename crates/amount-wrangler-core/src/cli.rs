//! `amount-wrangler "$5.2M"`: read amounts from the command line.

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::numbers::DecimalMark;
use crate::parse::{Cr, Reader};
use crate::text::quoted;
use crate::tool;
use crate::types::{Basis, Kind};
use crate::vocab::{exponent_of, Currency};

/// What the program prints, and its exit code: 0 when every amount was read, 1 when any was not,
/// 2 for a wrong option.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub out: String,
    pub err: String,
    pub code: i32,
}

const USAGE: &str = "usage: amount-wrangler [-h] [--header HEADER] [--label LABEL]
                       [--basis {gross,net}] [--currency CURRENCY]
                       [--decimal-mark {.,,}] [--cr {crore,credit}]
                       [--to SCALE | --json] [--version]
                       amount [amount ...]
";
const HELP: &str = "
Read written business amounts as exact values.

positional arguments:
  amount                an amount, quoted: \"€5.2 million\"

options:
  -h, --help            show this help message and exit
  --header HEADER       the table header above it: \"(US$ in millions)\"
  --label LABEL         the row it is in: \"Diluted EPS\"
  --basis {gross,net}
  --currency CURRENCY   for a bare number, or for $, ¥ and Rs
  --decimal-mark {.,,}  settles 1.234 and 12,50
  --cr {crore,credit}   settles 1,234.50 Cr
  --to SCALE            print it in million, crore, ...
  --json                one JSON object a line
  --version             show program's version number and exit

Put -- before an amount that starts with a dash: amount-wrangler -- \"-5 million\"
";
const OPTIONS: [&str; 10] = [
    "--header",
    "--label",
    "--basis",
    "--currency",
    "--decimal-mark",
    "--cr",
    "--to",
    "--json",
    "--version",
    "--help",
];

/// Run the program on its arguments, without the name of the program itself.
pub fn run(arguments: &[String]) -> Outcome {
    match read_options(arguments) {
        Ok(options) => options.run(),
        Err(outcome) => outcome,
    }
}

/// JSON on one line, with a space after each comma and colon.
fn spaced(value: &Value) -> String {
    use std::io::{Result, Write};

    struct Spaced;
    impl serde_json::ser::Formatter for Spaced {
        fn begin_array_value<W: Write + ?Sized>(&mut self, out: &mut W, first: bool) -> Result<()> {
            if first {
                Ok(())
            } else {
                out.write_all(b", ")
            }
        }
        fn begin_object_key<W: Write + ?Sized>(&mut self, out: &mut W, first: bool) -> Result<()> {
            if first {
                Ok(())
            } else {
                out.write_all(b", ")
            }
        }
        fn begin_object_value<W: Write + ?Sized>(&mut self, out: &mut W) -> Result<()> {
            out.write_all(b": ")
        }
    }
    let mut out = Vec::new();
    // Writing to memory does not fail.
    let _ = value.serialize(&mut serde_json::Serializer::with_formatter(&mut out, Spaced));
    String::from_utf8(out).unwrap_or_default()
}

#[derive(Default)]
struct Options {
    amounts: Vec<String>,
    /// Under the names that the tool has for them.
    settings: Map<String, Value>,
    to: Option<String>,
    json: bool,
}

fn wrong(message: String) -> Outcome {
    Outcome {
        err: format!("{USAGE}amount-wrangler: error: {message}\n"),
        code: 2,
        ..Outcome::default()
    }
}

fn read_options(arguments: &[String]) -> Result<Options, Outcome> {
    let mut options = Options::default();
    let mut rest = arguments.iter();
    let mut only_amounts = false;
    while let Some(argument) = rest.next() {
        let looks_negative = argument.strip_prefix('-').is_some_and(|n| {
            n.contains(' ') || n.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        });
        if only_amounts || !argument.starts_with('-') || argument == "-" || looks_negative {
            options.amounts.push(argument.clone());
            continue;
        }
        if argument == "--" {
            only_amounts = true;
            continue;
        }
        let (name, value) = match argument.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (argument.as_str(), None),
        };
        let matches: Vec<&str> = match name {
            "-h" => vec!["--help"],
            _ if OPTIONS.contains(&name) => vec![name],
            _ if name.len() > 2 => OPTIONS.into_iter().filter(|o| o.starts_with(name)).collect(),
            _ => Vec::new(),
        };
        let [name] = matches[..] else {
            return Err(wrong(if matches.is_empty() {
                format!("unrecognized arguments: {argument}")
            } else {
                format!("ambiguous option: {name} could match {}", matches.join(", "))
            }));
        };
        if matches!(name, "--help" | "--version" | "--json") {
            if value.is_some() {
                return Err(wrong(format!("argument {name}: ignored explicit argument")));
            }
            match name {
                "--json" => options.json = true,
                "--help" => {
                    return Err(Outcome { out: format!("{USAGE}{HELP}"), ..Outcome::default() });
                }
                _ => {
                    let out = format!("amount-wrangler {}\n", env!("CARGO_PKG_VERSION"));
                    return Err(Outcome { out, ..Outcome::default() });
                }
            }
            continue;
        }
        let value = value.or_else(|| rest.next().cloned());
        let Some(value) = value else {
            return Err(wrong(format!("argument {name}: expected one argument")));
        };
        let choice = |allowed: [&str; 2]| {
            if allowed.contains(&value.as_str()) {
                return Ok(());
            }
            let [a, b] = allowed.map(quoted);
            let value = quoted(&value);
            Err(wrong(format!("argument {name}: invalid choice: {value} (choose from {a}, {b})")))
        };
        let key = match name {
            "--header" => "header",
            "--label" => "label",
            "--basis" => {
                choice(["gross", "net"])?;
                "basis"
            }
            "--decimal-mark" => {
                choice([".", ","])?;
                "decimal_mark"
            }
            "--cr" => {
                choice(["crore", "credit"])?;
                "cr"
            }
            "--currency" => {
                if Currency::new(&value).is_err() {
                    let value = quoted(&value);
                    return Err(wrong(format!(
                        "argument --currency: unknown currency code {value}"
                    )));
                }
                "default_currency"
            }
            _ => {
                if exponent_of(&value).is_none() {
                    let value = quoted(&value);
                    return Err(wrong(format!("argument --to: unknown scale {value}")));
                }
                options.to = Some(value);
                continue;
            }
        };
        options.settings.insert(key.into(), json!(value));
    }
    if options.json && options.to.is_some() {
        return Err(wrong("argument --json: not allowed with argument --to".into()));
    }
    if options.amounts.is_empty() {
        return Err(wrong("the following arguments are required: amount".into()));
    }
    Ok(options)
}

impl Options {
    fn reader(&self) -> Reader {
        let get = |name: &str| self.settings.get(name).and_then(Value::as_str);
        let mut reader = Reader::new();
        if let Some(header) = get("header") {
            reader = reader.header(header);
        }
        if let Some(basis) = get("basis") {
            reader = reader.basis(if basis == "gross" { Basis::Gross } else { Basis::Net });
        }
        if let Some(Ok(currency)) = get("default_currency").map(Currency::new) {
            reader = reader.default_currency(currency);
        }
        if let Some(mark) = get("decimal_mark") {
            reader = reader.decimal_mark(if mark == "," {
                DecimalMark::Comma
            } else {
                DecimalMark::Dot
            });
        }
        if let Some(cr) = get("cr") {
            reader = reader.cr(if cr == "crore" { Cr::Crore } else { Cr::Credit });
        }
        match get("label") {
            Some(label) => reader.row(label),
            None => reader,
        }
    }

    fn run(&self) -> Outcome {
        let reader = self.reader();
        let mut done = Outcome::default();
        for text in &self.amounts {
            let found = reader.diagnose(text);
            if self.json {
                let mut call = self.settings.clone();
                call.insert("text".into(), json!(text));
                let mut line = Map::new();
                line.insert("text".into(), json!(text));
                // The settings were checked, so the call cannot be malformed.
                if let Ok(Value::Object(answer)) = tool::call(&call.into()) {
                    line.extend(answer);
                }
                done.out.push_str(&spaced(&line.into()));
                done.out.push('\n');
            }
            let Some(amount) = &found.amount else {
                done.code = 1;
                if !self.json {
                    done.err.push_str(&format!("{found}\n"));
                }
                continue;
            };
            if self.json {
                continue;
            }
            if let Some(scale) = &self.to {
                match amount.to(scale) {
                    Ok(value) => done.out.push_str(&format!("{value}\n")),
                    Err(error) => {
                        done.code = 1;
                        done.err.push_str(&format!("{error}\n"));
                    }
                }
                continue;
            }
            let ends = if amount.is_range() {
                format!("{} to {}", amount.low, amount.high)
            } else {
                amount.low.to_string()
            };
            let percent = if amount.kind == Kind::Percent { "%" } else { "" };
            let currency = amount.currency.map_or(String::new(), |c| format!(" {c}"));
            done.out.push_str(&format!("{ends}{percent}{currency}  ({amount})\n"));
            for note in &amount.notes {
                done.out.push_str(&format!("  note: {note}\n"));
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    fn ask(arguments: &[&str]) -> (String, String, i32) {
        let arguments: Vec<String> = arguments.iter().map(|a| a.to_string()).collect();
        let done = run(&arguments);
        (done.out, done.err, done.code)
    }

    #[test]
    fn prints_amounts() {
        assert_eq!(ask(&["€5.2 million"]).0, "5200000 EUR  (€5.2 million)\n");
        assert_eq!(ask(&["€5.2 million", "$80k", "--to", "million"]).0, "5.2\n0.08\n");
        assert_eq!(ask(&["-5 million"]).0, "-5000000  (-5 million)\n");
        let (out, err, code) = ask(&["--header", "(US$ in millions)", "--json", "391,035"]);
        assert!(
            out.starts_with(r#"{"text": "391,035", "status": "ok", "kind": "amount""#),
            "{out}"
        );
        assert_eq!((err.as_str(), code), ("", 0));
    }

    #[test]
    fn says_what_is_wrong() {
        let (out, err, code) = ask(&["1.234", "$5"]);
        assert!(code == 1 && err.contains("'1.234': unclear") && out.starts_with("5  ($5)"));
        for wrong in [
            &["5", "--to", "dozen"][..],
            &["5", "--currency", "XXX"],
            &["5", "--cr", "x"],
            &[],
            &["5", "--json", "--to", "million"],
            &["5", "--other"],
            &["5", "--header"],
        ] {
            assert_eq!(ask(wrong).2, 2, "{wrong:?}");
        }
        assert!(ask(&["--version"]).0.starts_with("amount-wrangler ") && ask(&["-h"]).2 == 0);
    }
}
