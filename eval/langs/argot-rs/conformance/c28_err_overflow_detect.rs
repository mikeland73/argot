// c28_err_overflow_detect: sum and product of two i64 values, `overflow`
// where the result does not fit.  Checked arithmetic: no wrap, no trap.
use argot_std::prelude::*;

fn show(v: Option<i64>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "overflow".to_string(),
    }
}

fn pair(line: &str) -> Option<(i64, i64)> {
    let mut words = line.split_whitespace();
    let a = words.next()?.parse::<i64>().ok()?;
    let b = words.next()?.parse::<i64>().ok()?;
    Some((a, b))
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match pair(&line) {
            Some((a, b)) => {
                root.console.println(&format!("{} {}", show(a.checked_add(b)), show(a.checked_mul(b))));
            }
            None => panic!("expected two 64-bit integers: {:?}", line),
        }
    }
}
