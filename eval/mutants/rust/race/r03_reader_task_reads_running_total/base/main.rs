use std::thread;

fn main() {
    let orders = vec![120u64, 75, 310, 42, 9];
    let mut total = 0u64;
    thread::scope(|s| {
        s.spawn(|| {
            for o in &orders {
                total += *o;
            }
        });
        s.spawn(|| {
            println!("orders queued: {}", orders.len());
        });
    });
    println!("total {}", total);
    let avg = total / orders.len() as u64;
    println!("average {}", avg);
    println!("largest {}", orders.iter().max().unwrap());
}
