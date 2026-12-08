// c13: word frequencies, by count descending, then word ascending (byte order).
use argot_std::prelude::*;

fn count_words(lines: &[String]) -> BTreeMap<String, u64> {
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for line in lines {
        for w in line.split_whitespace() {
            *counts.entry(w.to_string()).or_insert(0) += 1;
        }
    }
    counts
}

fn main() {
    let root = root();
    let mut lines: Vec<String> = Vec::new();
    while let Some(line) = root.console.read_line() {
        lines.push(line);
    }
    let mut rows: Vec<(String, u64)> = count_words(&lines).into_iter().collect();
    // String ordering is byte order.
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (word, n) in &rows {
        root.console.println(&format!("{} {}", word, n));
    }
}
