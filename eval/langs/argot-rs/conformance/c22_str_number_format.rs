// c22_str_number_format: decimal right-aligned in width 6, lower-case hex
// zero-padded to 4 digits, binary without padding.
use argot_std::prelude::*;

fn render(n: u64) -> String {
    format!("{:>6} {:04x} {:b}", n, n, n)
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match line.trim().parse::<u64>() {
            Ok(n) => root.console.println(&render(n)),
            Err(_) => panic!("not a non-negative integer: {:?}", line),
        }
    }
}
