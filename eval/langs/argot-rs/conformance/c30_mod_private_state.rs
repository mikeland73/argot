// c30_mod_private_state: module `bounded` exports `new`, `push`, `len` and
// `total`.  The fields of `Bounded` and the eviction helper are private to
// the module: main can neither read the representation nor call `evict`.
use argot_std::prelude::*;

mod bounded {
    use std::collections::VecDeque;

    pub struct Bounded {
        capacity: usize,
        items: VecDeque<i64>,
    }

    pub fn new(capacity: usize) -> Bounded {
        Bounded { capacity, items: VecDeque::new() }
    }

    impl Bounded {
        fn evict(&mut self) {
            self.items.pop_front();
        }

        pub fn push(&mut self, v: i64) {
            if self.capacity == 0 {
                return;
            }
            if self.items.len() == self.capacity {
                self.evict();
            }
            self.items.push_back(v);
        }

        pub fn len(&self) -> usize {
            self.items.len()
        }

        pub fn total(&self) -> i64 {
            self.items.iter().sum()
        }
    }
}

fn read_ints(console: &Console) -> Vec<i64> {
    let mut out = Vec::new();
    while let Some(line) = console.read_line() {
        for w in line.split_whitespace() {
            match w.parse::<i64>() {
                Ok(n) => out.push(n),
                Err(_) => panic!("not an integer: {:?}", w),
            }
        }
    }
    out
}

fn main() {
    let root = root();
    let ints = read_ints(&root.console);
    let (first, rest) = match ints.split_first() {
        Some(p) => p,
        None => panic!("missing capacity"),
    };
    let capacity = match usize::try_from(*first) {
        Ok(c) => c,
        Err(_) => panic!("capacity must not be negative"),
    };
    let mut b = bounded::new(capacity);
    for v in rest {
        b.push(*v);
        root.console.println(&format!("{} {}", b.len(), b.total()));
    }
}
