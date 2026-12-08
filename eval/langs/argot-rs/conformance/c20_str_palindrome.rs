// c20: palindrome test over ASCII letters and digits, ignoring case.
use argot_std::prelude::*;

fn is_palindrome(line: &str) -> bool {
    let kept: Vec<char> = line
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    kept.iter().eq(kept.iter().rev())
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        root.console.println(if is_palindrome(&line) { "yes" } else { "no" });
    }
}
