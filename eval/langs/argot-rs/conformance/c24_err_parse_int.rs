// c24_err_parse_int: `ok N` for a decimal integer with an optional leading
// minus sign that fits in i64, otherwise an error line; never stops early.
use argot_std::prelude::*;

fn parse(line: &str) -> Option<i64> {
    let s = line.trim_matches(' ');
    let body = s.strip_prefix('-').unwrap_or(s);
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // Only the sign and digits are left, so the one remaining failure is range.
    s.parse::<i64>().ok()
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match parse(&line) {
            Some(n) => root.console.println(&format!("ok {}", n)),
            None => root.console.println("error: not a number"),
        }
    }
}
