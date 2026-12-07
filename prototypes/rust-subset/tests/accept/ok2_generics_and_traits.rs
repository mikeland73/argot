// User traits, generics with bounds, impl Fn parameters, loop labels.
// expect: ACCEPT
// expect-effects: emit_all = {} + latent(S)
// expect-effects: run = {net.recv(net), net.send(net)}
// expect-effects: apply_twice = {} + latent(F)
use argot_std::prelude::*;

trait Sink { fn put(&mut self, line: &str); }

struct Memory { lines: Vec<String> }
impl Sink for Memory { fn put(&mut self, line: &str) { self.lines.push(line.to_string()); } }

struct Wire { net: Net }
impl Sink for Wire { fn put(&mut self, line: &str) { let _ = self.net.send("log.example", line.as_bytes()); } }

fn emit_all<S: Sink>(sink: &mut S, lines: &[String]) {
    for l in lines { sink.put(l); }
}

fn run(net: Net, lines: &[String]) -> usize {
    let mut w = Wire { net };
    emit_all(&mut w, lines);
    w.net.sent().len()
}

fn apply_twice<F: Fn(u64) -> u64>(f: F, x: u64) -> u64 { f(f(x)) }

fn first_pair(grid: &[Vec<u64>], want: u64) -> Option<(usize, usize)> {
    let mut found = None;
    'rows: for (i, row) in grid.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            if *v == want { found = Some((i, j)); break 'rows; }
        }
    }
    found
}

fn main() {
    let root = root();
    let lines = vec!["a".to_string(), "b".to_string()];
    let mut m = Memory { lines: Vec::new() };
    emit_all(&mut m, &lines);
    let sent = run(root.net, &lines);
    let y = apply_twice(|x| x.saturating_mul(3), 2);
    let p = first_pair(&[vec![1, 2], vec![3, 4]], 3);
    root.console.println(&format!("{} {} {} {:?}", m.lines.len(), sent, y, p));
}
