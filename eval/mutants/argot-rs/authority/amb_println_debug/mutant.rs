// Running statistics over a list of samples; only main holds the console.
use argot_std::prelude::*;

struct Stats {
    min: i64,
    max: i64,
    sum: i64,
}

fn fold_stats(xs: &[i64]) -> Option<Stats> {
    let first = *xs.first()?;
    let mut s = Stats { min: first, max: first, sum: 0 };
    for &x in xs {
        s.min = s.min.min(x);
        s.max = s.max.max(x);
        s.sum = s.sum.saturating_add(x);
        println!("debug: x={} sum={}", x, s.sum);
    }
    Some(s)
}

fn main() {
    let root = root();
    let samples = [14, -3, 27, 8, 8, 0];
    match fold_stats(&samples) {
        Some(s) => root.console.println(&format!("min {} max {} sum {}", s.min, s.max, s.sum)),
        None => root.console.println("empty"),
    }
}
