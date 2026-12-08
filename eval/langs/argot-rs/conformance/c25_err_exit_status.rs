// c25_err_exit_status: running total of positive integers; at the first line
// that is not one, print `fatal: line N`, stop reading and exit with status 2.
use argot_std::prelude::*;

/// The decimal digits of a positive integer (any length), most significant
/// first, or None if the line is not one.
fn positive(line: &str) -> Option<Vec<u8>> {
    let s = line.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits: Vec<u8> = s.bytes().skip_while(|b| *b == b'0').map(|b| b - b'0').collect();
    if digits.is_empty() { None } else { Some(digits) }
}

/// total += n, both as decimal digits, most significant first. The total has
/// no size limit, like the reference's integers.
fn add(total: &[u8], n: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let (mut a, mut b) = (total.iter().rev(), n.iter().rev());
    let mut carry = 0u8;
    loop {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() && carry == 0 {
            break;
        }
        let sum = x.copied().unwrap_or(0) + y.copied().unwrap_or(0) + carry;
        out.push(sum % 10);
        carry = sum / 10;
    }
    if out.is_empty() {
        out.push(0);
    }
    out.reverse();
    out
}

fn show(digits: &[u8]) -> String {
    digits.iter().map(|d| char::from(b'0' + *d)).collect()
}

fn main() -> Status {
    let root = root();
    let mut total: Vec<u8> = vec![0];
    let mut n = 0u64;
    while let Some(line) = root.console.read_line() {
        n += 1;
        match positive(&line) {
            Some(x) => {
                total = add(&total, &x);
                root.console.println(&show(&total));
            }
            None => {
                root.console.println(&format!("fatal: line {}", n));
                // Returning ends the program: nothing more is read.
                return match root.exit.code(2) {
                    Some(status) => status,
                    None => root.exit.fail(),
                };
            }
        }
    }
    root.exit.ok()
}
