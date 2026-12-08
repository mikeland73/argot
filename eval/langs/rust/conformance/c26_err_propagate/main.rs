// c26: parse -> validate -> compute.  Each stage returns a Result; the error
// value says which stage failed and is reported at one site in `main`.
use std::fmt;
use std::io::{self, BufRead};

enum StageError {
    Parse,
    Range(String),
}

impl fmt::Display for StageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StageError::Parse => write!(f, "parse: bad input"),
            StageError::Range(n) => write!(f, "range: {n} out of bounds"),
        }
    }
}

// An optionally signed run of ASCII digits is an integer even when it does
// not fit in i64.  Such a value is certainly outside 1..=100, so it is
// reported as a range error, with its decimal text in canonical form.
fn oversized(tok: &str) -> Option<String> {
    let (neg, digits) = match tok.as_bytes().first()? {
        b'-' => (true, &tok[1..]),
        b'+' => (false, &tok[1..]),
        _ => (false, tok),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    Some(format!("{}{}", if neg { "-" } else { "" }, digits))
}

fn parse(s: &str) -> Result<i64, StageError> {
    let tok = s.trim();
    tok.parse().map_err(|_| match oversized(tok) {
        Some(text) => StageError::Range(text),
        None => StageError::Parse,
    })
}

fn validate(n: i64) -> Result<i64, StageError> {
    if (1..=100).contains(&n) {
        Ok(n)
    } else {
        Err(StageError::Range(n.to_string()))
    }
}

fn compute(n: i64) -> i64 {
    100 / n
}

fn process(line: &str) -> Result<i64, StageError> {
    let n = parse(line)?;
    let n = validate(n)?;
    Ok(compute(n))
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        match process(&line) {
            Ok(v) => println!("{v}"),
            Err(e) => println!("{e}"),
        }
    }
}
