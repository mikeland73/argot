// c23: per line, the number of Unicode scalar values and of UTF-8 bytes.
use std::io::{self, Read};

fn main() {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .expect("stdin is not valid UTF-8");
    // Every line ends with '\n'; what follows the last newline is not a line.
    let mut lines: Vec<&str> = text.split('\n').collect();
    lines.pop();
    for line in lines {
        println!("{} {}", line.chars().count(), line.len());
    }
}
