use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    let (mut n_out, mut n_err) = (0u64, 0u64);
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (level, message) = line.split_once(' ').unwrap_or((&line, ""));
        match level {
            "out" => {
                writeln!(out, "{message}")?;
                n_out += 1;
            }
            "err" => {
                writeln!(err, "{message}")?;
                n_err += 1;
            }
            _ => {}
        }
    }
    writeln!(out, "out {n_out} err {n_err}")
}
