use std::io::{self, BufRead};

fn transpose(m: &[Vec<i64>]) -> Vec<Vec<i64>> {
    let cols = m.first().map_or(0, |row| row.len());
    (0..cols)
        .map(|j| m.iter().map(|row| row[j]).collect())
        .collect()
}

fn main() {
    let matrix: Vec<Vec<i64>> = io::stdin()
        .lock()
        .lines()
        .map(|line| line.expect("read stdin"))
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            line.split_whitespace()
                .map(|t| t.parse().expect("integer"))
                .collect()
        })
        .collect();

    for row in transpose(&matrix) {
        let cells: Vec<String> = row.iter().map(|x| x.to_string()).collect();
        println!("{}", cells.join(" "));
    }
}
