// c16: group names by first character with a map from char to list.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let mut groups: BTreeMap<char, Vec<String>> = BTreeMap::new();
    while let Some(line) = root.console.read_line() {
        let name = line.trim();
        if let Some(first) = name.chars().next() {
            groups.entry(first).or_default().push(name.to_string());
        }
    }
    // BTreeMap iterates in ascending key order; each list keeps input order.
    for (c, names) in &groups {
        root.console.println(&format!("{}: {}", c, names.join(",")));
    }
}
