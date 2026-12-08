// c23_str_utf8_lengths: per line, the number of Unicode scalar values and the
// number of UTF-8 bytes (line ending excluded).
use argot_std::prelude::*;

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        root.console.println(&format!("{} {}", line.chars().count(), line.len()));
    }
}
