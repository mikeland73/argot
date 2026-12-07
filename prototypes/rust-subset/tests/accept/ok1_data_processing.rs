// A pure data-processing program: collections, iterators, closures, string handling.
// expect: ACCEPT
use argot_std::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry { name: String, score: u64 }

fn parse_line(line: &str) -> Option<Entry> {
    let (name, score) = line.split_once(',')?;
    let score: u64 = score.trim().parse().ok()?;
    Some(Entry { name: name.trim().to_string(), score })
}

fn top(entries: &[Entry], n: usize) -> Vec<Entry> {
    let mut sorted: Vec<Entry> = entries.to_vec();
    sorted.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    sorted.into_iter().take(n).collect()
}

fn histogram(entries: &[Entry]) -> BTreeMap<u64, Vec<String>> {
    let mut h: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for e in entries {
        h.entry(e.score / 10).or_default().push(e.name.clone());
    }
    h
}

fn main() {
    let root = root();
    let text = "ada, 91\nbob, 78\ncy, 91\nbad line\n";
    let entries: Vec<Entry> = text.lines().filter_map(parse_line).collect();
    for e in top(&entries, 2) {
        root.console.println(&format!("{:?}", e));
    }
    let total: u64 = entries.iter().map(|e| e.score).fold(0, |a, b| a.saturating_add(b));
    root.console.println(&format!("total {} buckets {}", total, histogram(&entries).len()));
}
