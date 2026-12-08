// c25: running total of positive integers; the first bad line is fatal
// (exit status 2) and nothing after it is read.
use std::io::{self, BufRead};
use std::process::ExitCode;

fn positive(line: &str) -> Option<u64> {
    let s = line.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|&n| n > 0)
}

fn main() -> ExitCode {
    let mut stdin = io::stdin().lock();
    let mut line = String::new();
    let mut total: u64 = 0;
    let mut number = 0u64;
    loop {
        line.clear();
        if stdin.read_line(&mut line).expect("cannot read stdin") == 0 {
            return ExitCode::SUCCESS;
        }
        number += 1;
        match positive(&line) {
            Some(n) => {
                total += n;
                println!("{total}");
            }
            None => {
                println!("fatal: line {number}");
                return ExitCode::from(2);
            }
        }
    }
}
