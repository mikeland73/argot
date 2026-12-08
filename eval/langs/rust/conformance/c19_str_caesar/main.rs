use std::io::{self, BufRead};

fn rotate(c: char, shift: u8) -> char {
    let base = match c {
        'a'..='z' => b'a',
        'A'..='Z' => b'A',
        _ => return c,
    };
    (base + (c as u8 - base + shift) % 26) as char
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines().map(|l| l.expect("read stdin"));

    let k: i64 = lines
        .next()
        .expect("shift line")
        .trim()
        .parse()
        .expect("integer shift");
    // Normalise any shift, negative or large, into 0..26.
    let shift = k.rem_euclid(26) as u8;

    for line in lines {
        let out: String = line.chars().map(|c| rotate(c, shift)).collect();
        println!("{}", out);
    }
}
