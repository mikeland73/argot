// Normalises each input line to a lookup key and counts repeats.
use argot_std::prelude::*;
use std::collections::BTreeMap;

fn main() {
    let root = root();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    while let Some(line) = root.console.read_line() {
        let folded = line.trim().to_lowercase();
        let key: &str = folded.as_str();
        if key.is_empty() {
            continue;
        }
        *seen.entry(key.to_string()).or_insert(0) += 1;
    }
    for (k, n) in &seen {
        root.console.println(&format!("{} {}", k, n));
    }
    root.console.println(&format!("{} keys", seen.len()));
}
