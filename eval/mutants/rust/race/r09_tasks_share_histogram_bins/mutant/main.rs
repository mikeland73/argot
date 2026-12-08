use std::thread;

fn weight(i: usize) -> u32 {
    (0..=i as u32).sum()
}

fn main() {
    let mut bins = vec![0u32; 4];
    thread::scope(|s| {
        for i in 0..4usize {
            let all = &mut bins;
            s.spawn(move || {
                all[i % 2] += weight(i);
            });
        }
    });
    println!("bins {:?}", bins);
    let total: u32 = bins.iter().sum();
    println!("total {}", total);
    let fullest = bins.iter().max().unwrap();
    println!("fullest {}", fullest);
}
