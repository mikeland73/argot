// Normalises readings against the first one, read from stdin.
use argot_std::prelude::*;

fn parse_all(line: &str) -> Vec<i32> {
    let mut out = Vec::new();
    for w in line.split_whitespace() {
        if let Ok(n) = w.parse::<i32>() {
            out.push(n);
        }
    }
    out
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        let mut v = parse_all(&line);
        if v.is_empty() {
            root.console.println("empty");
            continue;
        }
        let first = v[0];
        for x in v.iter_mut() {
            *x = *x - first;
        }
        let shown: Vec<String> = v.iter().map(|x| x.to_string()).collect();
        root.console.println(&shown.join(" "));
    }
}
