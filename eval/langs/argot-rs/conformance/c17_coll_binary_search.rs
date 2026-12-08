// c17: binary search over an ascending list; the range is halved at each step.
use argot_std::prelude::*;

fn find(xs: &[i64], v: i64) -> Option<usize> {
    let mut lo = 0;
    let mut hi = xs.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if xs[mid] < v {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo < xs.len() && xs[lo] == v {
        Some(lo)
    } else {
        None
    }
}

fn main() {
    let root = root();
    let first = root.console.read_line().unwrap_or_default();
    let xs: Vec<i64> = first
        .split_whitespace()
        .map(|t| t.parse::<i64>().expect("list entries must be integers"))
        .collect();
    while let Some(line) = root.console.read_line() {
        let q = line.trim();
        if q.is_empty() {
            continue;
        }
        let v = q.parse::<i64>().expect("a query must be an integer");
        match find(&xs, v) {
            Some(i) => root.console.println(&i.to_string()),
            None => root.console.println("-1"),
        }
    }
}
