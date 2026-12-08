// Records steps through a closure and reports how many were recorded.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let mut log: Vec<String> = Vec::new();
    let mut step = 0;
    let mut record = |what: &str| {
        step += 1;
        log.push(format!("{}:{}", step, what));
    };
    record("open");
    record("write");
    let midway = log.len();
    record("close");
    root.console.println(&format!("midway {}", midway));
    for l in log.iter() {
        root.console.println(l);
    }
}
