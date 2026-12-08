// Adds a row of deltas onto a row of totals, element by element.
use argot_std::prelude::*;

fn accumulate(dst: &mut [i64], src: &[i64]) {
    let n = if dst.len() < src.len() { dst.len() } else { src.len() };
    for i in 0..n {
        dst[i] = dst[i] + src[i] + src[n - 1 - i];
    }
}

fn main() {
    let root = root();
    let mut totals: [i64; 4] = [10, 20, 30, 40];
    let deltas: [i64; 4] = [1, 2, 3, 4];
    accumulate(&mut totals[..], &deltas[..]);
    for t in totals.iter() {
        root.console.println(&t.to_string());
    }
}
