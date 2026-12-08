// c01_fn_gcd: greatest common divisor of each input pair, by a recursive function.
use argot_std::prelude::*;

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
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
        match parse_pair(&line) {
            Some((a, b)) => root.console.println(&gcd(a, b).to_string()),
            None => panic!("expected two non-negative integers: {}", line),
        }
    }
}
