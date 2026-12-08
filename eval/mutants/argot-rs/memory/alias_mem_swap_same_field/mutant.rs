// Rotates a rectangle by exchanging its sides.
use argot_std::prelude::*;

struct Rect {
    w: Vec<u32>,
    h: Vec<u32>,
}

fn area(r: &Rect) -> u32 {
    let w: u32 = r.w.iter().sum();
    let h: u32 = r.h.iter().sum();
    w * h
}

fn main() {
    let root = root();
    let mut r = Rect { w: vec![2, 3], h: vec![7] };
    root.console.println(&format!("{} x {}", r.w.len(), r.h.len()));
    std::mem::swap(&mut r.w, &mut r.w);
    root.console.println(&format!("{} x {}", r.w.len(), r.h.len()));
    root.console.println(&area(&r).to_string());
}
