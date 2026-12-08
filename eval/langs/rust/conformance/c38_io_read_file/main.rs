use std::fs;
use std::io::{self, BufRead, ErrorKind};

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let line = line?;
        let name = line.trim();
        match fs::read_to_string(name) {
            Ok(text) => {
                let xs: Vec<i64> = text
                    .split_whitespace()
                    .map(|t| t.parse().expect("an integer"))
                    .collect();
                println!("{} lines {} sum {}", name, xs.len(), xs.iter().sum::<i64>());
            }
            Err(e) if e.kind() == ErrorKind::NotFound => println!("{name} missing"),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
