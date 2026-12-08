// Appends an upper-case copy of every long word after the originals.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let mut words: Vec<String> = Vec::new();
    for w in "tiny lantern ox harbour".split(' ') {
        words.push(w.to_string());
    }
    let mut extra: Vec<String> = Vec::new();
    for w in words.iter() {
        if w.len() > 4 {
            extra.push(w.to_uppercase());
        }
    }
    words.extend(extra);
    for w in words.iter() {
        root.console.println(w);
    }
}
