// expect: ACCEPT
// Regression (Stage 0 integration): an indexed read or write through a slice
// reference was rejected with SUB003, because rustc lowers the bounds check to
// a compiler-made fake raw pointer.  80% of the safe corpus hit this.
use argot_std::prelude::*;

fn fill(a: &mut [i32], v: i32) {
    for i in 0..(a.len() as i32) {
        a[i as usize] = v + i;
    }
}

fn bump(a: &mut [i32], i: i32, v: i32) {
    if i >= 0 && i < (a.len() as i32) {
        a[i as usize] = a[i as usize] + v;
    }
}

fn at(a: &[i32], i: usize) -> i32 {
    a[i]
}

fn main() {
    let root = root();
    let mut a: [i32; 4] = [0; 4];
    fill(&mut a[..], 3);
    bump(&mut a[..], 1, 5);
    root.console.println(&format!("{}", at(&a[..], 1)));
}
