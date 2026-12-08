use std::fs;
use std::io::{self, Read, Write};

const OUT: &str = "out.txt";

fn main() -> io::Result<()> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;

    let mut text = String::with_capacity(input.len() + 1);
    for line in input.lines().rev() {
        text.push_str(&line.to_ascii_uppercase());
        text.push('\n');
    }
    fs::write(OUT, &text)?;

    let back = fs::read_to_string(OUT)?;
    let mut out = io::stdout().lock();
    out.write_all(back.as_bytes())?;
    writeln!(out, "wrote {} bytes", back.len())
}
