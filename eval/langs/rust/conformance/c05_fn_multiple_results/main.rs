use std::io::{self, BufRead};

/// Quotient and remainder together. The caller guarantees `b != 0`.
fn quot_rem(a: u64, b: u64) -> (u64, u64) {
    (a / b, a % b)
}

/// The smaller and the larger of the two, in that order.
fn lo_hi(a: u64, b: u64) -> (u64, u64) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let mut nums = line.split_whitespace().map(|t| t.parse::<u64>().expect("integer"));
        let a = nums.next().expect("first integer");
        let b = nums.next().expect("second integer");
        if b == 0 {
            println!("div by zero");
            continue;
        }
        let (q, r) = quot_rem(a, b);
        let (lo, hi) = lo_hi(a, b);
        println!("{q} {r} {lo} {hi}");
    }
}
