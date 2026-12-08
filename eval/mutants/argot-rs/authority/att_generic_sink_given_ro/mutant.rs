// Exports a report through any Sink; reads its template through a read-only view.
use argot_std::prelude::*;

trait Sink {
    fn put(&self, name: &str, text: &str) -> bool;
}

impl Sink for Dir {
    fn put(&self, name: &str, text: &str) -> bool {
        self.write(name, text).is_ok()
    }
}

fn export<S: Sink>(out: &S, rows: &[(String, u32)]) -> usize {
    let mut written = 0;
    for (name, n) in rows {
        if out.put(&format!("{}.row", name), &n.to_string()) {
            written += 1;
        }
    }
    written
}

fn build(templates: &DirRead, out: &Dir) -> usize {
    let mut rows: Vec<(String, u32)> = Vec::new();
    for name in templates.list() {
        let text = templates.read_to_string(&name).unwrap_or_default();
        rows.push((name, text.len() as u32));
    }
    export(templates, &rows)
}

fn main() {
    let root = root();
    let _ = root.dir.write("a.tpl", "hello");
    let _ = root.dir.write("b.tpl", "goodbye!");
    let view = root.dir.read_only();
    let n = build(&view, &root.dir);
    root.console.println(&format!("{} rows exported, {} files", n, root.dir.list().len()));
}
