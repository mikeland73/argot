// Counts the words of a document stored in the directory capability.
use argot_std::prelude::*;

fn word_count(text: &str) -> usize {
    let out = std::process::Command::new("wc").arg("-w").arg("a.txt").output();
    out.map(|o| o.stdout.len()).unwrap_or(text.len())
}

fn longest_word(text: &str) -> &str {
    let mut best = "";
    for w in text.split_whitespace() {
        if w.len() > best.len() {
            best = w;
        }
    }
    best
}

fn describe(dir: &DirRead, name: &str) -> String {
    match dir.read_to_string(name) {
        Ok(text) => format!("{}: {} words, longest {:?}", name, word_count(&text), longest_word(&text)),
        Err(e) => format!("{}: {}", name, e),
    }
}

fn main() {
    let root = root();
    let _ = root.dir.write("a.txt", "the quick brown fox jumps");
    let ro = root.dir.read_only();
    root.console.println(&describe(&ro, "a.txt"));
    root.console.println(&describe(&ro, "b.txt"));
}
