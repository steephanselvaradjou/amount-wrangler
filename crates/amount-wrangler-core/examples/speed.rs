//! Times one of the jobs that benchmarks/languages.py makes up. Without a job, it reads one amount.

use std::collections::HashMap;
use std::hint::black_box;
use std::time::{Duration, Instant};

use amount_wrangler::*;
use serde_json::Value;

fn texts(value: &Value) -> Vec<String> {
    let all = value.as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter().filter_map(|t| t.as_str()).map(String::from).collect()
}

fn job(job: &Value) -> Box<dyn Fn()> {
    let data = &job[job.as_array().map_or(1, Vec::len) - 1];
    let given = texts(data);
    let amounts = || -> Vec<Amount> { given.iter().map(|t| parse_amount(t).unwrap()).collect() };
    match job[0].as_str().unwrap_or("") {
        "read" => Box::new(move || {
            for text in &given {
                black_box(parse_amount(text).ok());
            }
        }),
        "cells" => {
            let header = job[1].as_str().unwrap_or("").to_string();
            let cells = data.as_array().cloned().unwrap_or_default();
            let cells: Vec<(String, Option<String>)> = cells
                .iter()
                .map(|c| (c[0].as_str().unwrap_or("").into(), c[1].as_str().map(String::from)))
                .collect();
            Box::new(move || {
                let column = Reader::new().header(&header);
                // A name that comes again is worked out once. Python remembers them by itself.
                let mut rows: HashMap<&str, Reader> = HashMap::new();
                for (cell, label) in &cells {
                    black_box(match label {
                        Some(label) => {
                            rows.entry(label).or_insert_with(|| column.row(label)).read(cell).ok()
                        }
                        None => column.read(cell).ok(),
                    });
                }
            })
        }
        "headers" => Box::new(move || {
            for text in &given {
                black_box(detect_scale(text).ok());
            }
        }),
        "find" => Box::new(move || {
            for text in &given {
                black_box(find_amounts(text));
            }
        }),
        "check" => {
            let sources = amounts();
            let texts = texts(&job[1]);
            Box::new(move || {
                for text in &texts {
                    black_box(check_text(text, &sources));
                }
            })
        }
        "write" => {
            let amounts = amounts();
            let format = Format::new().digits(1);
            Box::new(move || {
                for amount in &amounts {
                    black_box(format.write(amount).ok());
                }
            })
        }
        _ => {
            let amounts = amounts();
            Box::new(move || {
                let mut before = &amounts[amounts.len() - 1];
                for amount in &amounts {
                    black_box(agrees(amount, before, &Tolerance::default()));
                    before = amount;
                }
            })
        }
    }
}

fn timed(run: &dyn Fn()) -> Duration {
    let start = Instant::now();
    run();
    start.elapsed()
}

fn main() {
    let mut given = std::env::args().skip(1);
    let (Some(path), Some(name)) = (given.next(), given.next()) else {
        black_box(parse_amount("$5M").ok());
        return;
    };
    let jobs = std::fs::read_to_string(path).expect("the file of jobs");
    let jobs: Value = serde_json::from_str(&jobs).expect("jobs in JSON");
    let run = job(&jobs[&name]);
    let first = timed(&*run);
    let start = Instant::now();
    let mut again = first;
    while start.elapsed() < Duration::from_millis(500) {
        again = again.min(timed(&*run));
    }
    println!("[{}, {}]", first.as_secs_f64(), again.as_secs_f64());
}
