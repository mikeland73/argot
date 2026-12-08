// Prints a small multiplication table through a line-emitting helper.
use argot_std::prelude::*;

fn row(n: u32, upto: u32) -> String {
    let cells: Vec<String> = (1..=upto).map(|k| format!("{:>3}", n * k)).collect();
    cells.join(" ")
}

fn emit(console: &Console, line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{}", line);
}

fn table(console: &Console, size: u32) {
    for n in 1..=size {
        emit(console, &row(n, size));
    }
}

fn main() {
    let root = root();
    table(&root.console, 4);
}
