// Prints a framed title for each input line.
use argot_std::prelude::*;

fn banner(name: &str) -> String {
    let line = format!("== {} ==", name.trim());
    line
}

fn main() {
    let root = root();
    let mut count = 0;
    while let Some(line) = root.console.read_line() {
        if line.trim().is_empty() {
            continue;
        }
        root.console.println(&banner(&line));
        count += 1;
    }
    root.console.println(&format!("{} titles", count));
}
