// SPDX-License-Identifier: MPL-2.0

//! Command-line front-end for cosmic-calc. Processes any argument string with
//! the same pipeline as the GUI: currency conversion first, math eval second.

#[path = "../currency.rs"]
mod currency;

use std::process::ExitCode;

const ALLOWED: &str =
    "0123456789.,+-*/()%^ \tabcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn sanitize(s: &str) -> String {
    s.chars().filter(|c| ALLOWED.contains(*c)).collect()
}

fn normalize_for_eval(s: &str) -> String {
    let s = s.replace(',', ".");
    let trimmed = s
        .trim()
        .trim_end_matches(|c: char| matches!(c, '+' | '-' | '*' | '/' | '^' | '%'));
    match trimmed.chars().next() {
        Some('+' | '*' | '/' | '^' | '%') => format!("0{trimmed}"),
        _ => trimmed.to_string(),
    }
}

fn format_num(v: f64) -> String {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e16 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn convert(conv: &currency::Conversion) -> Result<String, String> {
    if conv.from == conv.to {
        return Ok(currency::format_amount(conv.amount, &conv.to));
    }

    let mut cache = currency::load_cache();
    let rate = match currency::lookup(&cache, &conv.from).and_then(|r| r.get(&conv.to).copied()) {
        Some(r) => r,
        None => {
            let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
            let rates = rt.block_on(currency::fetch_base(conv.from.clone()))?;
            let rate = rates
                .get(&conv.to)
                .copied()
                .ok_or_else(|| format!("no rate {} -> {}", conv.from, conv.to))?;
            currency::insert(&mut cache, conv.from.clone(), rates);
            currency::save_cache(&cache);
            rate
        }
    };
    Ok(currency::format_amount(conv.amount * rate, &conv.to))
}

const HELP: &str = "calc - keyboard-driven expression calculator (CLI front-end for cosmic-calc)

USAGE:
    calc <expression>

EXPRESSIONS:
    Math       calc 2+2              quote when using * ( ): calc '(3+4)*2^3'
               operators: + - * / % ^   functions: sin, cos, sqrt, ln, ...
    Currency   calc 100 USD in EUR  convert between ISO 4217 codes
               calc 5 EUR           omit target for the default (CZK; EUR for CZK)
               rates via frankfurter.dev, cached 1h in the user cache dir

OPTIONS:
    -h, --help    Show this help

Exits non-zero on an invalid expression.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }

    let input = args.join(" ");
    let expr = sanitize(&input).trim().to_string();
    if expr.is_empty() {
        eprintln!("usage: calc <expression>  (try: calc --help)");
        return ExitCode::FAILURE;
    }

    if let Some(conv) = currency::parse(&expr) {
        return match convert(&conv) {
            Ok(s) => {
                println!("{s}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let normalized = normalize_for_eval(&expr);
    match meval::eval_str(&normalized) {
        Ok(v) => {
            println!("{}", format_num(v));
            ExitCode::SUCCESS
        }
        Err(_) => {
            eprintln!("error: invalid expression: {expr}");
            ExitCode::FAILURE
        }
    }
}
