use argot_std::prelude::*;
use std::collections::BTreeMap;

fn initial(word: &String) -> char {
    word.chars().next().unwrap_or('?')
}

fn build_index(words: &[String]) -> BTreeMap<char, Vec<String>> {
    let mut index: BTreeMap<char, Vec<String>> = BTreeMap::new();
    let keys = par_map(words, |w| { index.entry(initial(w)).or_default().push(w.clone()); initial(w) });
    for (k, w) in keys.iter().zip(words.iter()) {
        index.entry(*k).or_default().push(w.clone());
    }
    index
}

fn main() {
    let root = root();
    let words: Vec<String> = ["apple", "avocado", "banana", "blueberry", "cherry"]
        .iter()
        .map(|w| w.to_string())
        .collect();
    let index = build_index(&words);
    for (k, ws) in index.iter() {
        root.console.println(&format!("{}: {}", k, ws.join(" ")));
    }
}
