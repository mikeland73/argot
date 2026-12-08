// c29_mod_two_units: module `stats` exports `mean_floor` and `spread`; the
// main module imports them.  (An Argot program is one source file, so the two
// modules are an inline `mod` and the crate root.)
use argot_std::prelude::*;
use stats::{mean_floor, spread};

mod stats {
    /// Floor of the arithmetic mean; None for an empty slice.
    pub fn mean_floor(xs: &[i64]) -> Option<i64> {
        if xs.is_empty() {
            return None;
        }
        let sum: i64 = xs.iter().sum();
        Some(sum.div_euclid(xs.len() as i64))
    }

    /// Largest value minus smallest value; None for an empty slice.
    pub fn spread(xs: &[i64]) -> Option<i64> {
        let hi = xs.iter().max()?;
        let lo = xs.iter().min()?;
        Some(hi - lo)
    }
}

fn parse_line(line: &str) -> Vec<i64> {
    line.split_whitespace()
        .map(|w| match w.parse::<i64>() {
            Ok(n) => n,
            Err(_) => panic!("not an integer: {:?}", w),
        })
        .collect()
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        let xs = parse_line(&line);
        match (mean_floor(&xs), spread(&xs)) {
            (Some(m), Some(s)) => root.console.println(&format!("{} {}", m, s)),
            _ => panic!("a line needs at least one integer"),
        }
    }
}
