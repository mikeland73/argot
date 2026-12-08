use std::io::{self, BufRead};

fn is_palindrome(line: &str) -> bool {
    let mut chars = line
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase());
    // Walk inward from both ends; stops when the two cursors meet.
    while let (Some(a), Some(b)) = (chars.next(), chars.next_back()) {
        if a != b {
            return false;
        }
    }
    true
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        println!("{}", if is_palindrome(&line) { "yes" } else { "no" });
    }
}
