use std::thread;

fn main() {
    let mut inventory = vec![10u32, 20, 30];
    let snapshot = inventory.clone();
    let reporter = thread::spawn(move || snapshot.iter().sum::<u32>());
    inventory.push(40);
    inventory.push(50);
    let before = reporter.join().unwrap();
    let after: u32 = inventory.iter().sum();
    println!("sum at snapshot: {}", before);
    println!("sum now: {}", after);
    println!("items now: {}", inventory.len());
    if after > before {
        println!("stock grew by {}", after - before);
    }
    for (i, q) in inventory.iter().enumerate() {
        println!("slot {} holds {}", i, q);
    }
}
