// c34: sum of the squares of the decimal digits of each input, one par_map element each.
use argot_std::prelude::*;

fn digit_square_sum(text: &String) -> u32 {
    text.chars().filter_map(|c| c.to_digit(10)).map(|d| d * d).sum()
}

fn main() {
    let root = root();
    let mut inputs: Vec<String> = Vec::new();
    while let Some(line) = root.console.read_line() {
        inputs.extend(line.split_whitespace().map(|t| t.to_string()));
    }
    // par_map keeps input order whatever the schedule.
    let results = par_map(&inputs, |t| digit_square_sum(t));
    for r in &results {
        root.console.println(&r.to_string());
    }
}
