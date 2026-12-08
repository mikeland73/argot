// c19: Caesar shift of ASCII letters, case preserved, any integer shift.
use argot_std::prelude::*;

fn rotate(c: char, base: u8, shift: u8) -> char {
    // c is an ASCII letter with the given base ('a' or 'A'); shift is in 0..26.
    let offset = (c as u8 - base + shift) % 26;
    (base + offset) as char
}

fn caesar(line: &str, shift: u8) -> String {
    line.chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                rotate(c, b'a', shift)
            } else if c.is_ascii_uppercase() {
                rotate(c, b'A', shift)
            } else {
                c
            }
        })
        .collect()
}

fn main() {
    let root = root();
    let first = root.console.read_line().unwrap_or_default();
    let k = first.trim().parse::<i64>().expect("line 1 must be an integer shift");
    let shift = k.rem_euclid(26) as u8;
    while let Some(line) = root.console.read_line() {
        root.console.println(&caesar(&line, shift));
    }
}
