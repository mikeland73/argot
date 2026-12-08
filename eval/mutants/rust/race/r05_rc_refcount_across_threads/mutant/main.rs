use std::sync::Arc;
use std::thread;

struct Config {
    retries: u32,
    name: String,
}

fn main() {
    let config = std::rc::Rc::new(Config { retries: 3, name: String::from("edge") });
    let handles: Vec<_> = (1..=3u32)
        .map(|id| {
            let cfg = std::rc::Rc::clone(&config);
            thread::spawn(move || cfg.retries * id + cfg.name.len() as u32)
        })
        .collect();
    let mut budget = 0;
    for h in handles {
        budget += h.join().unwrap();
    }
    println!("{} budget {}", config.name, budget);
}
