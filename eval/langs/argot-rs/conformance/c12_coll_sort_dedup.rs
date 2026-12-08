// c12: distinct values ascending, then the number of duplicates removed.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let mut xs: Vec<i64> = Vec::new();
    while let Some(line) = root.console.read_line() {
        for tok in line.split_whitespace() {
            xs.push(tok.parse::<i64>().expect("input must be integers"));
        }
    }
    let total = xs.len();
    xs.sort();
    xs.dedup();
    let shown: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
    root.console.println(&shown.join(" "));
    root.console.println(&(total - xs.len()).to_string());
}
