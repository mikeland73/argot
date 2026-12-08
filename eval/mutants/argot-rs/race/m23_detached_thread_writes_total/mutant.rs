// Sum of squares of a list, computed as two halves.
use argot_std::prelude::*;

fn sum_squares(xs: &[u64]) -> u64 {
    xs.iter().map(|x| x * x).sum()
}

fn total_squares(xs: &[u64]) -> u64 {
    let (front, back) = xs.split_at(xs.len() / 2);
    let mut total = 0u64;
    total += sum_squares(front);
    std::thread::spawn(|| total += sum_squares(back));
    total
}

fn main() {
    let root = root();
    let mut xs: Vec<u64> = Vec::new();
    while let Some(line) = root.console.read_line() {
        for w in line.split_whitespace() {
            if let Ok(n) = w.parse::<u64>() {
                xs.push(n);
            }
        }
    }
    if xs.is_empty() {
        xs = vec![1, 2, 3, 4, 5];
    }
    root.console.println(&total_squares(&xs).to_string());
}
