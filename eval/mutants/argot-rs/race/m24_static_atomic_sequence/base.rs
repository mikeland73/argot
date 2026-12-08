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

fn slugs(titles: &[String]) -> Vec<String> {
    let plain = par_map(titles, |t| slug(t));
    plain.iter().enumerate().map(|(i, s)| format!("{}-{}", i, s)).collect()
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
