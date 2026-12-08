// c33: split the input into 4 consecutive chunks and sum each in its own par_map task.
use argot_std::prelude::*;

const TASKS: usize = 4;

/// Consecutive chunks whose sizes differ by at most one, the larger ones first.
fn split(xs: &[i64], k: usize) -> Vec<Vec<i64>> {
    let (base, extra) = (xs.len() / k, xs.len() % k);
    let mut rest = xs;
    let mut chunks = Vec::new();
    for i in 0..k {
        let size = if i < extra { base + 1 } else { base };
        let (head, tail) = rest.split_at(size);
        chunks.push(head.to_vec());
        rest = tail;
    }
    chunks
}

fn main() {
    let root = root();
    let mut xs: Vec<i64> = Vec::new();
    while let Some(line) = root.console.read_line() {
        xs.extend(line.split_whitespace().filter_map(|t| t.parse::<i64>().ok()));
    }
    let chunks = split(&xs, TASKS);
    // One task per chunk; par_map returns the sums in chunk order.
    let sums: Vec<i64> = par_map(&chunks, |c| c.iter().sum::<i64>());
    let shown: Vec<String> = sums.iter().map(|s| s.to_string()).collect();
    root.console.println(&shown.join(" "));
    root.console.println(&sums.iter().sum::<i64>().to_string());
}
