use argot_std::prelude::*;

struct Stats {
    max: i64,
    min: i64,
}

fn reading(raw: &String) -> i64 {
    raw.trim().parse::<i64>().unwrap_or(0)
}

fn summarise(raw: &[String]) -> Stats {
    let mut stats = Stats { max: i64::MIN, min: i64::MAX };
    let vals = par_map(raw, |r| { stats.max = stats.max.max(reading(r)); reading(r) });
    for v in vals.iter() {
        stats.max = stats.max.max(*v);
        stats.min = stats.min.min(*v);
    }
    stats
}

fn main() {
    let root = root();
    let raw: Vec<String> = ["12", " -4", "33 ", "7", "bad", "19"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let s = summarise(&raw);
    root.console.println(&format!("min={} max={}", s.min, s.max));
}
