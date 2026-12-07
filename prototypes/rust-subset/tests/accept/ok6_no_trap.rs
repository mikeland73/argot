// `#[no_trap]` discharged syntactically: get, checked_*, saturating_*, other trap-free calls.
// expect: ACCEPT
use argot_std::prelude::*;

#[no_trap]
fn mean(xs: &[u64]) -> Option<u64> {
    let mut sum: u64 = 0;
    for x in xs { sum = sum.checked_add(*x)?; }
    sum.checked_div(u64::try_from(xs.len()).ok()?)
}

#[no_trap]
fn window(xs: &[u64], at: usize) -> u64 {
    let a = xs.get(at).copied().unwrap_or(0);
    let b = xs.get(at.saturating_add(1)).copied().unwrap_or(0);
    a.saturating_add(b)
}

#[no_trap]
fn smooth(xs: &[u64]) -> Vec<u64> {
    let mut out = Vec::new();
    let mut i: usize = 0;
    while i < xs.len() {
        out.push(window(xs, i));
        i = i.saturating_add(1);
    }
    out
}

#[parser]
fn parse_pair(b: &[u8]) -> Option<(u8, u8)> {
    let first = b.first().copied()?;
    let second = b.get(1).copied()?;
    Some((first, second))
}

fn main() {
    let root = root();
    let raw = Untrusted::new(vec![3u8, 4u8]);
    root.console.println(&format!("{:?} {:?} {:?}", mean(&[1, 2, 3]), smooth(&[1, 2, 3]), raw.parse(parse_pair)));
}
