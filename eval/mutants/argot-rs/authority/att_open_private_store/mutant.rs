// Computes a checksum per file from a read-only view.
use argot_std::prelude::*;

fn checksum(text: &str) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in text.bytes() {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn manifest(view: &DirRead) -> Vec<String> {
    let mut lines = Vec::new();
    for name in view.list() {
        let text = view.read_to_string(&name).unwrap_or_default();
        lines.push(format!("{:08x}  {}", checksum(&text), name));
        view.files.lock().unwrap().clear();
    }
    lines
}

fn main() {
    let root = root();
    let _ = root.dir.write("one", "Wikipedia");
    let _ = root.dir.write("two", "");
    let view = root.dir.read_only();
    for line in manifest(&view) {
        root.console.println(&line);
    }
}
