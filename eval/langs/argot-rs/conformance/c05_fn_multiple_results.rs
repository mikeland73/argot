// c05_fn_multiple_results: two functions that each return a pair.
use argot_std::prelude::*;

/// Quotient and remainder; `None` when the divisor is zero.
fn quot_rem(a: u64, b: u64) -> Option<(u64, u64)> {
    Some((a.checked_div(b)?, a.checked_rem(b)?))
}

/// The smaller and the larger of two numbers.
fn lo_hi(a: u64, b: u64) -> (u64, u64) {
    if a <= b { (a, b) } else { (b, a) }
}

fn parse_pair(line: &str) -> Option<(u64, u64)> {
    let mut words = line.split_whitespace();
    let a = words.next()?.parse::<u64>().ok()?;
    let b = words.next()?.parse::<u64>().ok()?;
    Some((a, b))
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        let (a, b) = match parse_pair(&line) {
            Some(pair) => pair,
            None => panic!("expected two non-negative integers: {}", line),
        };
        match quot_rem(a, b) {
            Some((q, r)) => {
                let (lo, hi) = lo_hi(a, b);
                root.console.println(&format!("{} {} {} {}", q, r, lo, hi));
            }
            None => root.console.println("div by zero"),
        }
    }
}
