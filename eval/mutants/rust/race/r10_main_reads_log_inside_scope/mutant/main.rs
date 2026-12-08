use std::thread;

fn main() {
    let steps = ["fetch", "parse", "check", "emit"];
    let mut log: Vec<String> = Vec::new();
    thread::scope(|s| {
        s.spawn(|| {
            for (i, name) in steps.iter().enumerate() {
                log.push(format!("step {} {}", i, name));
            }
        });
        println!("worker started, {} entries so far", log.len());
    });
    println!("entries: {}", log.len());
    for line in &log {
        println!("{}", line);
    }
    println!("last: {}", log.last().unwrap());
    println!("first: {}", log[0]);
}
