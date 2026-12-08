// c04_fn_mutual_recursion: parity by two mutually recursive functions.
use argot_std::prelude::*;

fn is_even(n: u32) -> bool {
    if n == 0 { true } else { is_odd(n - 1) }
}

fn is_odd(n: u32) -> bool {
    if n == 0 { false } else { is_even(n - 1) }
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        let n: u32 = line.trim().parse().expect("integer in 0..=200");
        root.console.println(if is_even(n) { "even" } else { "odd" });
    }
}
