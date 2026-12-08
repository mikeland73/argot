use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

static NEXT_ID: std::cell::Cell<u32> = std::cell::Cell::new(1);

fn next_id() -> u32 {
    NEXT_ID.replace(NEXT_ID.get() + 1)
}

fn main() {
    let handles: Vec<_> = (0..4)
        .map(|_| thread::spawn(|| (next_id(), next_id())))
        .collect();
    let mut ids = Vec::new();
    for h in handles {
        let (a, b) = h.join().unwrap();
        ids.push(a);
        ids.push(b);
    }
    ids.sort();
    println!("ids {:?}", ids);
    println!("next would be {}", next_id());
}
