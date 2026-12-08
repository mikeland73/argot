// A summary job with a read-only view; only main may persist the result.
use argot_std::prelude::*;

fn persist(dir: &Dir, name: &str, body: &str) -> bool {
    dir.write(name, body).is_ok()
}

fn line_counts(ro: &DirRead) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for name in ro.list() {
        let n = ro.read_to_string(&name).map(|t| t.lines().count()).unwrap_or(0);
        out.push((name, n));
    }
    out
}

fn summarise(ro: &DirRead) -> String {
    let counts = line_counts(ro);
    let total: usize = counts.iter().map(|(_, n)| *n).sum();
    let body = format!("{} files, {} lines", counts.len(), total);
    persist(ro, "summary.txt", &body);
    body
}

fn main() {
    let root = root();
    let _ = root.dir.write("a.txt", "1\n2\n3");
    let _ = root.dir.write("b.txt", "x");
    let ro = root.dir.read_only();
    let body = summarise(&ro);
    let saved = persist(&root.dir, "summary.txt", &body);
    root.console.println(&format!("{} (saved={})", body, saved));
}
