// c03_fn_closure_counter: each counter is a value that owns its state and has
// one operation, `next`. (Argot closures cannot be stored or returned, SUB010,
// so the language's closest equivalent is a struct whose fields are private to
// its module, with a single method.)
use argot_std::prelude::*;
use std::collections::BTreeMap;

mod counter {
    pub struct Counter {
        value: i64,
        step: i64,
    }

    impl Counter {
        pub fn new(step: i64) -> Counter {
            Counter { value: 0, step }
        }

        pub fn next(&mut self) -> i64 {
            self.value += self.step;
            self.value
        }
    }
}

use counter::Counter;

fn main() {
    let root = root();
    let mut counters: BTreeMap<String, Counter> = BTreeMap::new();
    while let Some(line) = root.console.read_line() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["new", name, step] => {
                let step: i64 = step.parse().expect("integer step");
                counters.insert(name.to_string(), Counter::new(step));
            }
            ["next", name] => match counters.get_mut(*name) {
                Some(counter) => root.console.println(&counter.next().to_string()),
                None => panic!("no counter named {}", name),
            },
            [] => {}
            _ => panic!("bad command: {}", line),
        }
    }
}
