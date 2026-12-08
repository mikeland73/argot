use std::thread;

fn fill(part: &mut [u32], seed: u32) {
    for (i, x) in part.iter_mut().enumerate() {
        *x = seed + i as u32;
    }
}

fn main() {
    let mut data = vec![0u32; 8];
    let (left, right) = data.split_at_mut(4);
    thread::scope(|s| {
        s.spawn(|| fill(left, 100));
        s.spawn(|| fill(right, 200));
    });
    println!("{:?}", data);
    let sum: u32 = data.iter().sum();
    println!("sum {}", sum);
    println!("first {} last {}", data[0], data[7]);
}
