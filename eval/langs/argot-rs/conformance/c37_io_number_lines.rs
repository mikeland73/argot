// c37_io_number_lines: copy stdin to stdout with `N: ` before each line, then
// `lines N bytes B`, where B counts every input byte, newlines included.
use argot_std::prelude::*;

fn main() {
    let root = root();
    // The raw bytes: `read_line` would drop the line endings that B counts.
    let data = root.console.read_bytes();
    let text = String::from_utf8_lossy(&data);
    let mut lines: Vec<&str> = text.split('\n').collect();
    // A final newline ends the last line; it does not start an empty one.
    if lines.last() == Some(&"") {
        lines.pop();
    }
    for (i, line) in lines.iter().enumerate() {
        root.console.println(&format!("{}: {}", i + 1, line));
    }
    root.console.println(&format!("lines {} bytes {}", lines.len(), data.len()));
}
