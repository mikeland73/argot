// c35: count words per shard in parallel, each task returning its own table; the parent merges.
use argot_std::prelude::*;

type Counts = BTreeMap<String, u64>;

fn count(shard: &String) -> Counts {
    let mut table = Counts::new();
    for word in shard.split_whitespace() {
        *table.entry(word.to_string()).or_insert(0) += 1;
    }
    table
}

fn merge(parts: Vec<Counts>) -> Counts {
    let mut total = Counts::new();
    for part in parts {
        for (word, n) in part {
            *total.entry(word).or_insert(0) += n;
        }
    }
    total
}

fn main() {
    let root = root();
    let mut shards: Vec<String> = Vec::new();
    while let Some(line) = root.console.read_line() {
        if !line.is_empty() {
            shards.push(line);
        }
    }
    let total = merge(par_map(&shards, |s| count(s)));
    for (word, n) in &total {
        root.console.println(&format!("{} {}", word, n));
    }
}
