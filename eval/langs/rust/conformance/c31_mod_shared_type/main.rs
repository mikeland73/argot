mod fmt;
mod money;
mod parse;

use money::Money;
use std::io::{self, BufRead};

fn main() {
    let mut total = Money::ZERO;
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is readable text");
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        let amount = parse::parse(text).expect("amount with two decimals");
        total = total.add(amount);
    }
    println!("{}", fmt::render(total));
}
