// Keeps a score board and appends a bonus entry derived from the best score.
use argot_std::prelude::*;

fn best_index(scores: &[u32]) -> usize {
    let mut at = 0;
    for i in 1..scores.len() {
        if scores[i] > scores[at] {
            at = i;
        }
    }
    at
}

fn main() {
    let root = root();
    let mut scores: Vec<u32> = vec![12, 40, 7, 33];
    let at = best_index(&scores);
    let best = &scores[at];
    scores.push(scores.len() as u32);
    scores.push(*best / 2);
    root.console.println(&format!("best {} at {}", best, at));
    let shown: Vec<String> = scores.iter().map(|s| s.to_string()).collect();
    root.console.println(&shown.join(","));
}
