use std::thread;

fn main() {
    let input = [5u32, 1, 4, 2, 8, 6, 3];
    let mut results = vec![0u32; 4];
    thread::scope(|s| {
        for (chunk, out) in input.chunks(2).zip(results.iter_mut()) {
            s.spawn(move || {
                *out = chunk.iter().sum();
            });
        }
    });
    println!("chunk sums {:?}", results);
    let total: u32 = results.iter().sum();
    println!("total {}", total);
    let direct: u32 = input.iter().sum();
    println!("matches direct sum: {}", total == direct);
    println!("chunks {}", results.len());
    println!("largest chunk sum {}", results.iter().max().unwrap());
}
