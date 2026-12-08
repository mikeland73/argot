// c27: all-or-nothing batches against a balance that may never go negative.
use std::io::{self, BufRead};

/// The balance after the whole batch, or None if any prefix of it would make
/// the balance negative.  The caller's balance is untouched either way.
fn apply(balance: i64, batch: &[i64]) -> Option<i64> {
    batch.iter().try_fold(balance, |bal, &x| {
        let next = bal + x;
        (next >= 0).then_some(next)
    })
}

fn main() {
    let (mut balance, mut applied, mut rejected) = (0i64, 0u32, 0u32);
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        let batch: Vec<i64> = line
            .split_whitespace()
            .map(|t| t.parse().expect("not an integer"))
            .collect();
        match apply(balance, &batch) {
            Some(next) => {
                balance = next;
                applied += 1;
                println!("{balance}");
            }
            None => {
                rejected += 1;
                println!("rolled back");
            }
        }
    }
    println!("final {balance} applied {applied} rejected {rejected}");
}
