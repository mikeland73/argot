// Counts words from stdin and reports each change of a word's count.
use argot_std::prelude::*;
use std::collections::BTreeMap;

fn main() {
    let root = root();
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    while let Some(line) = root.console.read_line() {
        for w in line.split_whitespace() {
            let key = w.to_lowercase();
            let old = counts.get(&key).cloned();
            let next = match old {
                Some(n) => n + 1,
                None => 1,
            };
            counts.insert(key.clone(), next);
            root.console.println(&format!("{}: {:?} -> {}", key, old, next));
        }
    }
    root.console.println(&counts.len().to_string());
}
