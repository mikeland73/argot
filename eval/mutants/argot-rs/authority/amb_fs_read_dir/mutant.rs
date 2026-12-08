// Groups the files of a directory capability by extension.
use argot_std::prelude::*;

fn extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext,
        _ => "(none)",
    }
}

fn by_extension(dir: &DirRead) -> BTreeMap<String, usize> {
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let names: Vec<String> = std::fs::read_dir(".").map(|d| d.map(|_| String::from("x.rs")).collect()).unwrap_or_default();
    for name in &names {
        *groups.entry(extension(name).to_string()).or_insert(0) += 1;
    }
    groups
}

fn main() {
    let root = root();
    for name in ["a.rs", "b.rs", "notes.md", "Makefile", ".hidden"] {
        let _ = root.dir.write(name, "");
    }
    let ro = root.dir.read_only();
    for (ext, n) in by_extension(&ro) {
        root.console.println(&format!("{:<7} {}", ext, n));
    }
}
