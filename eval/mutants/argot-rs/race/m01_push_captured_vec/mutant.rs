use argot_std::prelude::*;

fn long_words(words: &[String], min: usize) -> Vec<String> {
    let mut long = Vec::new();
    let lens = par_map(words, |w| { if w.chars().count() >= min { long.push(w.clone()); } w.chars().count() });
    for (w, n) in words.iter().zip(lens.iter()) {
        if *n >= min {
            long.push(w.clone());
        }
    }
    long
}

fn main() {
    let root = root();
    let words: Vec<String> = "the quick brown fox jumps over the lazy dog"
        .split(' ')
        .map(|w| w.to_string())
        .collect();
    let long = long_words(&words, 5);
    root.console.println(&long.join(","));
}
