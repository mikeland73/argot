mod imperial;
mod metric;

use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is readable text");
        let mm: i64 = line.trim().parse().expect("an integer length in millimetres");
        println!("{} / {}", metric::describe(mm), imperial::describe(mm));
    }
}
