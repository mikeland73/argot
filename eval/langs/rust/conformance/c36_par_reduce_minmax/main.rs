use std::io::{self, Read};
use std::thread;

fn min_max(shard: &str) -> (i64, i64) {
    let mut xs = shard
        .split_whitespace()
        .map(|t| t.parse::<i64>().expect("an integer"));
    let first = xs.next().expect("a non-empty shard");
    xs.fold((first, first), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("stdin is readable text");
    let shards: Vec<&str> = input.split('\n').filter(|l| !l.is_empty()).collect();

    // One scoped thread per shard; joining in spawn order keeps shard order.
    let results: Vec<(i64, i64)> = thread::scope(|s| {
        let tasks: Vec<_> = shards
            .iter()
            .map(|&shard| s.spawn(move || min_max(shard)))
            .collect();
        tasks.into_iter().map(|t| t.join().expect("task panicked")).collect()
    });

    for (lo, hi) in &results {
        println!("{lo} {hi}");
    }
    let lo = results.iter().map(|r| r.0).min().expect("at least one shard");
    let hi = results.iter().map(|r| r.1).max().expect("at least one shard");
    println!("{lo} {hi}");
}
