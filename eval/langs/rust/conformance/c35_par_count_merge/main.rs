use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read};
use std::thread;

fn count(shard: &str) -> HashMap<&str, u64> {
    let mut table = HashMap::new();
    for word in shard.split_whitespace() {
        *table.entry(word).or_insert(0) += 1;
    }
    table
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("stdin is readable text");
    let shards: Vec<&str> = input.split('\n').filter(|l| !l.is_empty()).collect();

    // Each task builds and returns its own table; nothing is shared.
    let tables: Vec<HashMap<&str, u64>> = thread::scope(|s| {
        let tasks: Vec<_> = shards
            .iter()
            .map(|&shard| s.spawn(move || count(shard)))
            .collect();
        tasks.into_iter().map(|t| t.join().expect("task panicked")).collect()
    });

    // The parent merges after every task has finished.
    let mut total: BTreeMap<&str, u64> = BTreeMap::new();
    for table in tables {
        for (word, n) in table {
            *total.entry(word).or_insert(0) += n;
        }
    }
    for (word, n) in &total {
        println!("{word} {n}");
    }
}
