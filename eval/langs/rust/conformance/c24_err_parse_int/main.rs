// c24: report each line as `ok N` or `error: not a number`, never stopping.
use std::io::{self, BufRead};

/// A decimal integer with an optional leading minus sign that fits in i64.
fn parse(line: &str) -> Option<i64> {
    let s = line.trim_matches(' ');
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok() // fails exactly when the value is out of i64 range
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        match parse(&line) {
            Some(n) => println!("ok {n}"),
            None => println!("error: not a number"),
        }
    }
}
