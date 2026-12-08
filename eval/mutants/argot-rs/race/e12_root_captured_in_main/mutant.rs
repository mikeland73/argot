use argot_std::prelude::*;

fn backoff(attempt: &u32) -> u64 {
    let base = 100u64 << (*attempt).min(6);
    base.min(5000)
}

fn main() {
    let root = root();
    let attempts: Vec<u32> = (0..8).collect();
    let now = root.clock.now();
    let delays = par_map(&attempts, |a| backoff(a) + root.clock.now() - now);
    let mut schedule = Vec::new();
    let mut at = 0;
    for d in delays.iter() {
        at += *d;
        schedule.push(at);
    }
    root.console.println(&format!("retry offsets {:?} (clock ok {})", schedule, now <= root.clock.now()));
}
