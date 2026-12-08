use std::io::{self, BufRead};

fn is_even(n: u32) -> bool {
    if n == 0 {
        true
    } else {
        is_odd(n - 1)
    }
}

fn is_odd(n: u32) -> bool {
    if n == 0 {
        false
    } else {
        is_even(n - 1)
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let n: u32 = line.trim().parse().expect("integer");
        println!("{}", if is_even(n) { "even" } else { "odd" });
    }
}
