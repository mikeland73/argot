use argot_std::prelude::*;
use std::collections::BTreeMap;

fn collatz_len(start: &u64) -> u32 {
    let mut n = *start;
    let mut steps = 1;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

fn table(starts: &[u64]) -> BTreeMap<u64, u32> {
    let memo = std::cell::RefCell::new(BTreeMap::new());
    let lens = par_map(starts, |s| *memo.borrow_mut().entry(*s).or_insert(collatz_len(s)));
    let mut cache = memo.into_inner();
    for (s, l) in starts.iter().zip(lens.iter()) {
        cache.insert(*s, *l);
    }
    cache
}

fn main() {
    let root = root();
    let t = table(&[6, 7, 27, 97, 6]);
    for (k, v) in t.iter() {
        root.console.println(&format!("{} -> {}", k, v));
    }
}
