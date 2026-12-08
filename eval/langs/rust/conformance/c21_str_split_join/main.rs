// c21: split each line on commas, trim spaces and tabs around every field,
// keep empty fields, print the fields joined by `|` and the field count.
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin is not valid UTF-8");
        let fields: Vec<&str> = line
            .split(',')
            .map(|f| f.trim_matches(|c| c == ' ' || c == '\t'))
            .collect();
        println!("{} {}", fields.join("|"), fields.len());
    }
}
