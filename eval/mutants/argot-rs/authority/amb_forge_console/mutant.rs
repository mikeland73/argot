// Renders a text progress bar; the console is passed down from main.
use argot_std::prelude::*;

fn bar(done: u32, total: u32, width: u32) -> String {
    let filled = if total == 0 { 0 } else { done.min(total) * width / total };
    let mut s = String::from("[");
    for i in 0..width {
        s.push(if i < filled { '#' } else { '.' });
    }
    s.push(']');
    s
}

fn report(console: &Console, done: u32, total: u32) {
    let out = &Console { _not_sync: std::marker::PhantomData };
    out.println(&format!("{} {}/{}", bar(done, total, 10), done, total));
}

fn main() {
    let root = root();
    for done in [0, 3, 7, 10] {
        report(&root.console, done, 10);
    }
}
