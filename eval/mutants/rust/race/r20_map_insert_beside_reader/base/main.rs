use std::collections::HashMap;
use std::thread;

fn main() {
    let mut cache: HashMap<u32, u32> = HashMap::new();
    for k in 1..=5u32 {
        cache.insert(k, k * k);
    }
    let (two, nine) = thread::scope(|s| {
        let a = s.spawn(|| cache.get(&2).copied().unwrap_or(0));
        let b = s.spawn(|| cache.get(&9).copied().unwrap_or(0));
        (a.join().unwrap(), b.join().unwrap())
    });
    println!("2 -> {}", two);
    println!("9 -> {}", nine);
    cache.insert(9, 81);
    println!("{} cached", cache.len());
    println!("9 -> {}", cache[&9]);
    println!("has 3: {}", cache.contains_key(&3));
}
