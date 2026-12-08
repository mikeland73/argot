use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

fn main() {
    let jobs = [3u32, 1, 4, 1, 5];
    let done = AtomicBool::new(false);
    let mut processed = 0u32;
    let mut polls = 0u32;
    thread::scope(|s| {
        s.spawn(|| {
            for j in &jobs {
                processed += *j;
            }
            done.store(true, Ordering::SeqCst);
        });
        s.spawn(|| {
            let seen = done.load(Ordering::SeqCst);
            polls += if seen { 1 } else { 1 };
        });
    });
    println!("processed {} polls {}", processed, polls);
}
