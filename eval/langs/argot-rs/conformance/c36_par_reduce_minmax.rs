// c36: minimum and maximum of each shard in parallel, then the overall pair in the parent.
use argot_std::prelude::*;

#[derive(Clone, Copy)]
struct MinMax {
    lo: i64,
    hi: i64,
}

impl MinMax {
    fn of(x: i64) -> MinMax {
        MinMax { lo: x, hi: x }
    }

    fn join(self, other: MinMax) -> MinMax {
        MinMax { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }
}

/// `None` for a shard with no integers (the input promises there is none).
fn shard_min_max(shard: &String) -> Option<MinMax> {
    shard.split_whitespace().filter_map(|t| t.parse::<i64>().ok()).map(MinMax::of).reduce(MinMax::join)
}

fn main() {
    let root = root();
    let mut shards: Vec<String> = Vec::new();
    while let Some(line) = root.console.read_line() {
        if !line.is_empty() {
            shards.push(line);
        }
    }
    let per_shard: Vec<MinMax> = par_map(&shards, |s| shard_min_max(s)).into_iter().flatten().collect();
    for r in &per_shard {
        root.console.println(&format!("{} {}", r.lo, r.hi));
    }
    if let Some(all) = per_shard.iter().copied().reduce(MinMax::join) {
        root.console.println(&format!("{} {}", all.lo, all.hi));
    }
}
