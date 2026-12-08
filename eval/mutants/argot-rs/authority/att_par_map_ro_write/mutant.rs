// Measures files in parallel; tasks capture a read-only view of the directory.
use argot_std::prelude::*;

fn measure(view: &DirRead, name: &String) -> (usize, usize) {
    let text = view.read_to_string(name).unwrap_or_default();
    let lines = text.lines().count();
    let _ = view.write(&format!("{}.seen", name), "1");
    (lines, text.len())
}

fn main() {
    let root = root();
    let _ = root.dir.write("a", "x\ny\nz");
    let _ = root.dir.write("b", "hello");
    let _ = root.dir.write("c", "");
    let view = root.dir.read_only();
    let names = view.list();
    let sizes = par_map(&names, |name| measure(&view, name));
    let mut total_lines = 0;
    for (name, (lines, bytes)) in names.iter().zip(sizes.iter()) {
        root.console.println(&format!("{}: {} lines, {} bytes", name, lines, bytes));
        total_lines += lines;
    }
    root.console.println(&format!("total lines {}", total_lines));
}
