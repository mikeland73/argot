// Idioms next to the holes closed in the second adversarial round: they must stay legal.
// expect: ACCEPT
// expect-effects: show = {}
// expect-effects: call = {fs.read(f, d), fs.write(f, d)}
// expect-effects: Buf.Write.write_str = {}
use argot_std::prelude::*;
use std::fmt::Write;
#[derive(Debug, Clone, PartialEq)]
struct P { x: u32, y: Vec<u8>, z: (u8, String), a: u8, b: u8, c: u8, d: u8 }
#[derive(Debug)]
enum E<T> { A(T), B { p: P } }
struct Buf { s: String }
impl std::fmt::Write for Buf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result { self.s.push_str(s); Ok(()) }
}
#[no_trap]
fn show(p: &P) -> String { format!("{:?}", p) }
#[no_trap]
fn show_e(e: &E<P>) -> String { format!("{:?}", e) }
#[no_trap]
fn stats(s: &str, v: &[u32]) -> (usize, usize, Option<u32>, usize) {
    let mut n = 0usize;
    for (i, x) in v.iter().enumerate() { if *x > 3 { n = n.saturating_add(i); } }
    let tail = s.get(1..).unwrap_or("");
    (s.chars().count(), tail.split(' ').filter(|w| !w.is_empty()).count(), v.iter().copied().last(), n)
}
#[no_trap]
fn small(a: u8, b: u8) -> usize { (a..b).count() }
fn call(f: fn(&Dir) -> u8, d: &Dir) -> Option<u8> { Some(d).map(|x| f(x)) }
fn save(d: &Dir) -> u8 { let _ = d.write("a", "b"); 1 }
fn idx(v: &[u32]) -> Vec<(usize, u32)> { v.iter().copied().enumerate().skip(1).collect() }
fn main() {
    let root = root();
    let p = P { x: 1, y: vec![1], z: (1, "s".to_string()), a: 0, b: 0, c: 0, d: 0 };
    let mut b = Buf { s: String::new() };
    let _ = write!(b, "{} {}", show(&p), show_e(&E::B { p: p.clone() }));
    let e: E<P> = E::A(p.clone());
    let _ = writeln!(b, "{:?} {:?} {} {:?} {:?}", e, stats("a b", &[1, 5]), small(1, 9), call(save, &root.dir), idx(&[1, 2]));
    let mut s = String::new();
    for i in 0.. { if i > 3 { break; } let _ = write!(s, "{}", i); }
    assert_eq!(small(1, 9), 8);
    root.console.println(&b.s);
    root.console.println(&s);
}
