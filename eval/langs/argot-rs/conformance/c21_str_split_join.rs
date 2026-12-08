// c21_str_split_join: split each line on commas, trim spaces and tabs around
// every field, keep empty fields, print the fields joined by `|` and their count.
use argot_std::prelude::*;

fn fields(line: &str) -> Vec<&str> {
    line.split(',').map(|f| f.trim_matches(|c| c == ' ' || c == '\t')).collect()
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        let fs = fields(&line);
        root.console.println(&format!("{} {}", fs.join("|"), fs.len()));
    }
}
