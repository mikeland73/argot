// c28: sum and product of two i64 values, `overflow` where one does not fit.
use std::io::{self, BufRead};

fn show(v: Option<i64>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "overflow".to_string(),
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        let mut nums = line
            .split_whitespace()
            .map(|t| t.parse::<i64>().expect("not a 64-bit integer"));
        let a = nums.next().expect("two integers per line");
        let b = nums.next().expect("two integers per line");
        println!("{} {}", show(a.checked_add(b)), show(a.checked_mul(b)));
    }
}
