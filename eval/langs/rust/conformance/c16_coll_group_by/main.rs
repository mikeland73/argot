use std::collections::BTreeMap;
use std::io::{self, BufRead};

fn main() {
    // BTreeMap iterates its keys in ascending order; each Vec keeps input order.
    let mut groups: BTreeMap<char, Vec<String>> = BTreeMap::new();

    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let name = line.trim();
        if let Some(first) = name.chars().next() {
            groups.entry(first).or_default().push(name.to_string());
        }
    }

    for (key, names) in &groups {
        println!("{}: {}", key, names.join(","));
    }
}
