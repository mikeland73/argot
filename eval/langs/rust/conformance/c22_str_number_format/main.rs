// c22: decimal right-aligned in width 6, hex zero-padded to 4 digits, binary.
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        let n: u64 = line.trim().parse().expect("not a non-negative integer");
        println!("{n:6} {n:04x} {n:b}");
    }
}
