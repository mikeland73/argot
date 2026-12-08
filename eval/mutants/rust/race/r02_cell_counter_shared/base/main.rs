use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

fn main() {
    let words = ["alpha", "by", "gamma", "to", "epsilon", "zeta", "a", "theta"];
    let hits = AtomicU32::new(0);
    thread::scope(|s| {
        for chunk in words.chunks(3) {
            let hits = &hits;
            s.spawn(move || {
                for w in chunk {
                    if w.len() > 3 {
                        hits.fetch_add(1, Ordering::SeqCst);
                    }
                }
            });
        }
    });
    println!("long words: {}", hits.into_inner());
    println!("all words: {}", words.len());
}
