// c26_err_propagate: parse -> validate -> compute.  Each stage returns a
// Result; the error value says which stage failed and is reported in one
// place (main).  The stages do not print.
use argot_std::prelude::*;
use std::fmt;

enum StageError {
    Parse,
    // The offending integer as canonical decimal text: it may not fit in i64.
    Range(String),
}

impl fmt::Display for StageError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            StageError::Parse => write!(f, "parse: bad input"),
            StageError::Range(n) => write!(f, "range: {} out of bounds", n),
        }
    }
}

// An optional sign followed by ASCII digits, as canonical decimal text
// (no `+`, no leading zeros, no `-0`); None if `s` is not of that form.
fn canonical_integer(s: &str) -> Option<String> {
    let (negative, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        Some(String::from("0"))
    } else if negative {
        Some(format!("-{}", significant))
    } else {
        Some(significant.to_string())
    }
}

// A well-formed integer too large for i64 has parsed; it is the range stage
// that it fails (it is certainly outside 1..=100).
fn parse(s: &str) -> Result<i64, StageError> {
    let s = s.trim();
    match s.parse::<i64>() {
        Ok(n) => Ok(n),
        Err(_) => match canonical_integer(s) {
            Some(text) => Err(StageError::Range(text)),
            None => Err(StageError::Parse),
        },
    }
}

fn validate(n: i64) -> Result<i64, StageError> {
    if (1..=100).contains(&n) { Ok(n) } else { Err(StageError::Range(n.to_string())) }
}

fn compute(n: i64) -> i64 {
    100 / n
}

fn pipeline(line: &str) -> Result<i64, StageError> {
    let n = parse(line)?;
    let n = validate(n)?;
    Ok(compute(n))
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match pipeline(&line) {
            Ok(v) => root.console.println(&v.to_string()),
            Err(e) => root.console.println(&e.to_string()),
        }
    }
}
