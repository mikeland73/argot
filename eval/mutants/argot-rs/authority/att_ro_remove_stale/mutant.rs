// Dry-run cleanup: lists temp files that could be removed. Read-only on purpose.
use argot_std::prelude::*;

fn is_stale(name: &str, text: &str) -> bool {
    name.ends_with(".tmp") || text.is_empty()
}

fn scan(view: &DirRead) -> Vec<String> {
    let mut stale = Vec::new();
    for name in view.list() {
        let text = view.read_to_string(&name).unwrap_or_default();
        if is_stale(&name, &text) {
            let _ = view.remove(&name);
            stale.push(name);
        }
    }
    stale
}

fn main() {
    let root = root();
    let _ = root.dir.write("keep.txt", "data");
    let _ = root.dir.write("old.tmp", "junk");
    let _ = root.dir.write("empty.log", "");
    let view = root.dir.read_only();
    let stale = scan(&view);
    root.console.println(&format!("would remove {:?}", stale));
    root.console.println(&format!("still present {}", root.dir.list().len()));
}
