use std::sync::Mutex;
use std::thread;

fn main() {
    let prices = Mutex::new(vec![10u32, 20, 30]);
    thread::scope(|s| {
        s.spawn(|| {
            for p in [40, 50, 60, 70] {
                prices.lock().unwrap().push(p);
            }
        });
        let first: &u32 = prices.lock().unwrap().first().unwrap();
        let doubled = first * 2;
        println!("first price {}", first);
        println!("doubled {}", doubled);
    });
    let all = prices.into_inner().unwrap();
    println!("{} prices", all.len());
    println!("sum {}", all.iter().sum::<u32>());
}
