// c15: transpose a rectangular matrix. Cells are kept as the tokens that were
// read (no arithmetic is needed), so they are printed back exactly.
use argot_std::prelude::*;

fn transpose(m: &[Vec<String>]) -> Vec<Vec<String>> {
    let cols = m.first().map_or(0, |row| row.len());
    (0..cols)
        .map(|j| m.iter().map(|row| row[j].clone()).collect())
        .collect()
}

fn main() {
    let root = root();
    let mut m: Vec<Vec<String>> = Vec::new();
    while let Some(line) = root.console.read_line() {
        let row: Vec<String> = line.split_whitespace().map(|t| t.to_string()).collect();
        if !row.is_empty() {
            m.push(row);
        }
    }
    for row in &transpose(&m) {
        root.console.println(&row.join(" "));
    }
}
