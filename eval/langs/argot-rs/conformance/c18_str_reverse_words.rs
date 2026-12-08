// c18: the words of each line in reverse order, single-spaced.
use argot_std::prelude::*;

fn reverse_words(line: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().rev().collect();
    words.join(" ")
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        root.console.println(&reverse_words(&line));
    }
}
