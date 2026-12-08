use std::io::{self, BufRead};

/// Lower-bound binary search: the half-open range [lo, hi) halves each step.
fn find(xs: &[i64], v: i64) -> Option<usize> {
    let (mut lo, mut hi) = (0, xs.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if xs[mid] < v {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    (lo < xs.len() && xs[lo] == v).then_some(lo)
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines().map(|l| l.expect("read stdin"));

    let xs: Vec<i64> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .map(|t| t.parse().expect("integer"))
        .collect();

    for line in lines {
        let q = line.trim();
        if q.is_empty() {
            continue;
        }
        let v: i64 = q.parse().expect("integer query");
        match find(&xs, v) {
            Some(i) => println!("{}", i),
            None => println!("-1"),
        }
    }
}
