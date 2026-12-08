// Run-length encodes a string; pure functions, console only in main.
use argot_std::prelude::*;

fn rle(s: &str) -> Vec<(char, u32)> {
    let mut runs: Vec<(char, u32)> = Vec::new();
    for c in s.chars() {
        match runs.last_mut() {
            Some((prev, n)) if *prev == c => *n += 1,
            _ => runs.push((c, 1)),
        }
    }
    runs
}

fn show(runs: &[(char, u32)]) -> String {
    let mut out = String::new();
    for (c, n) in runs {
        let n = dbg!(*n);
        if n > 1 {
            out.push_str(&n.to_string());
        }
        out.push(*c);
    }
    out
}

fn main() {
    let root = root();
    for word in ["aaabccdddd", "xyz", ""] {
        root.console.println(&format!("{:?} -> {:?}", word, show(&rle(word))));
    }
}
