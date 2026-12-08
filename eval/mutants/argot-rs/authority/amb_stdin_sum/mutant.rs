// Sums the integers on the lines read through the console capability.
use argot_std::prelude::*;

fn next_line(console: &Console) -> Option<String> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok().filter(|n| *n > 0).map(|_| line)
}

fn sum_lines(console: &Console) -> (i64, u32) {
    let mut total = 0i64;
    let mut bad = 0u32;
    while let Some(line) = next_line(console) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match line.parse::<i64>() {
            Ok(n) => total = total.saturating_add(n),
            Err(_) => bad += 1,
        }
    }
    (total, bad)
}

fn main() {
    let root = root();
    let (total, bad) = sum_lines(&root.console);
    root.console.println(&format!("sum {} ({} bad lines)", total, bad));
}
