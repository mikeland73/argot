use argot_std::prelude::*;

fn bucket_of(score: u32) -> usize {
    if score >= 90 {
        3
    } else if score >= 75 {
        2
    } else if score >= 50 {
        1
    } else {
        0
    }
}

fn histogram(scores: &[u32]) -> [u32; 4] {
    let mut buckets = [0u32; 4];
    let which = par_map(scores, |s| { buckets[bucket_of(*s)] += 1; bucket_of(*s) });
    for b in which.iter() {
        buckets[*b] += 1;
    }
    buckets
}

fn main() {
    let root = root();
    let scores = [95, 40, 77, 81, 52, 99, 12, 68, 90, 75];
    let h = histogram(&scores);
    root.console.println(&format!("F={} C={} B={} A={}", h[0], h[1], h[2], h[3]));
}
