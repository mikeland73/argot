// Mirrors the low half of a buffer into the high half.
use argot_std::prelude::*;

fn mirror(lo: &mut [u8], hi: &mut [u8]) {
    let n = lo.len();
    for i in 0..n {
        if i < hi.len() {
            hi[i] = lo[n - 1 - i];
            lo[n - 1 - i] = 0;
        }
    }
}

fn main() {
    let root = root();
    let mut buf: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8];
    {
        let lo = &mut buf[..5];
        let hi = &mut buf[3..];
        mirror(lo, hi);
    }
    let shown: Vec<String> = buf.iter().map(|b| b.to_string()).collect();
    root.console.println(&shown.join(" "));
}
