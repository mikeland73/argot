use std::io::{self, BufRead};

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let mut nums = line.split_whitespace().map(|t| t.parse::<u64>().expect("integer"));
        let a = nums.next().expect("first integer");
        let b = nums.next().expect("second integer");
        println!("{}", gcd(a, b));
    }
}
