use argot_std::prelude::*;

fn score(sample: &Vec<i32>) -> i32 {
    let n = sample.len().max(1) as i32;
    sample.iter().sum::<i32>() / n
}

fn above_threshold(samples: &[Vec<i32>], threshold: i32) -> Vec<bool> {
    let adaptive = std::sync::RwLock::new(threshold);
    let scores = par_map(samples, |s| { let t = *adaptive.read().unwrap(); *adaptive.write().unwrap() = t.max(score(s)); score(s) - t + threshold });
    let mut flags = Vec::new();
    for s in scores.iter() {
        flags.push(*s > threshold);
    }
    flags
}

fn main() {
    let root = root();
    let samples = vec![vec![3, 9, 12], vec![40, 44], vec![], vec![21, 19, 23, 25]];
    let flags = above_threshold(&samples, 20);
    root.console.println(&format!("{:?}", flags));
}
