// Mirrors text files from a read-only source into a writable destination.
use argot_std::prelude::*;

fn store(dst: &Dir, name: &str, text: &str) -> bool {
    dst.write(name, text).is_ok()
}

fn normalise(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end()).collect();
    lines.join("\n")
}

fn mirror(src: &DirRead, dst: &Dir) -> usize {
    let mut copied = 0;
    for name in src.list() {
        if !name.ends_with(".txt") {
            continue;
        }
        if let Ok(text) = src.read_to_string(&name) {
            let target = format!("mirror/{}", name);
            if store(dst, &target, &normalise(&text)) {
                copied += 1;
            }
        }
    }
    copied
}

fn main() {
    let root = root();
    let _ = root.dir.write("a.txt", "one  \ntwo ");
    let _ = root.dir.write("b.bin", "raw");
    let src = root.dir.read_only();
    let n = mirror(&src, &root.dir);
    root.console.println(&format!("copied {} of {}", n, src.list().len()));
}
