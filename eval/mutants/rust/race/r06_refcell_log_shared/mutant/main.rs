use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    let log = Arc::new(std::cell::RefCell::new(Vec::new()));
    let mut handles = Vec::new();
    for id in 0..4u32 {
        let log = Arc::clone(&log);
        handles.push(thread::spawn(move || {
            let value = id * 10 + 1;
            log.borrow_mut().push(value);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let mut seen = log.borrow().clone();
    seen.sort();
    println!("{:?}", seen);
    println!("{} entries", seen.len());
}
