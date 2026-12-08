// c29: main module.  The statistics live in the `stats` module (stats.rs).
mod stats;

use stats::{mean_floor, spread};
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        let xs: Vec<i64> = line
            .split_whitespace()
            .map(|t| t.parse().expect("not an integer"))
            .collect();
        let mean = mean_floor(&xs).expect("a line needs at least one integer");
        let range = spread(&xs).expect("a line needs at least one integer");
        println!("{mean} {range}");
    }
}
