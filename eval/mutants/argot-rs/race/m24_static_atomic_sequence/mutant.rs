use argot_std::prelude::*;

fn slug(title: &String) -> String {
    let mut s = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    s.trim_matches('-').to_string()
}

static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn slugs(titles: &[String]) -> Vec<String> {
    par_map(titles, |t| format!("{}-{}", SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed), slug(t)))
}

fn main() {
    let root = root();
    let titles: Vec<String> = ["Hello, World!", "Rust & Races", "  Part 2: Effects "]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for s in slugs(&titles).iter() {
        root.console.println(s);
    }
}
