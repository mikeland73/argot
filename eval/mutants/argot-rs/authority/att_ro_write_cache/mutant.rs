// Resolves include lines against a read-only view of the source directory.
use argot_std::prelude::*;

fn expand(src: &DirRead, name: &str, depth: u32) -> String {
    let text = match src.read_to_string(name) {
        Ok(t) => t,
        Err(_) => return format!("<missing {}>\n", name),
    };
    let mut out = String::new();
    let _ = src.write(&format!("{}.cache", name), &text);
    for line in text.lines() {
        match line.strip_prefix("include ") {
            Some(inner) if depth < 4 => out.push_str(&expand(src, inner.trim(), depth + 1)),
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

fn main() {
    let root = root();
    let _ = root.dir.write("main.txt", "title\ninclude part.txt\nend");
    let _ = root.dir.write("part.txt", "alpha\ninclude gone.txt\nbeta");
    let ro = root.dir.read_only();
    let full = expand(&ro, "main.txt", 0);
    for line in full.lines() {
        root.console.println(line);
    }
}
