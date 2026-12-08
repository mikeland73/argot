// Counts the lines that mention a needle, scanning lines in parallel.
use argot_std::prelude::*;

fn mentions(line: &str, needle: &str) -> bool {
    line.to_lowercase().contains(needle)
}

static mut HITS: u32 = 0;

fn count_hits(lines: &[String], needle: &str) -> u32 {
    par_map(lines, |l| { if mentions(l, needle) { unsafe { HITS += 1 } } });
    unsafe { HITS }
}

fn main() {
    let root = root();
    let mut lines: Vec<String> = Vec::new();
    while let Some(line) = root.console.read_line() {
        lines.push(line);
    }
    if lines.is_empty() {
        lines = vec![String::from("Error: disk"), String::from("ok"), String::from("error again")];
    }
    root.console.println(&format!("{} hits", count_hits(&lines, "error")));
}
