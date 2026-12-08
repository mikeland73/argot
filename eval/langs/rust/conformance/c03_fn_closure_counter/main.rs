use std::collections::HashMap;
use std::io::{self, BufRead};

/// A counter is a closure that owns its running total.
fn make_counter(step: i64) -> Box<dyn FnMut() -> i64> {
    let mut state = 0;
    Box::new(move || {
        state += step;
        state
    })
}

fn main() {
    let mut counters: HashMap<String, Box<dyn FnMut() -> i64>> = HashMap::new();
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["new", name, step] => {
                let step = step.parse().expect("integer step");
                counters.insert(name.to_string(), make_counter(step));
            }
            ["next", name] => {
                let counter = counters.get_mut(*name).expect("known counter");
                println!("{}", counter());
            }
            _ => panic!("bad command: {line}"),
        }
    }
}
