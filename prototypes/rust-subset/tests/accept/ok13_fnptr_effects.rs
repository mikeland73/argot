// A function pointer is charged where it is made and where it is called.
// expect: ACCEPT
// expect-effects: via_ptr = {fs.read(d), fs.write(d)}
// expect-effects: apply = {fs.read(f, d), fs.write(f, d)}
use argot_std::prelude::*;
fn save(d: &Dir) { let _ = d.write("a", "b"); }
fn apply(f: fn(&Dir), d: &Dir) { f(d) }
fn via_ptr(d: &Dir) { apply(save, d) }
fn main() { let root = root(); via_ptr(&root.dir); }
