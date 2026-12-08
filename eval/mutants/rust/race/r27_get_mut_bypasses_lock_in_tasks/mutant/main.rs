use std::sync::Mutex;
use std::thread;

fn squares(lo: u32, hi: u32) -> Vec<u32> {
    (lo..hi).map(|n| n * n).collect()
}

fn main() {
    let mut found = Mutex::new(Vec::new());
    thread::scope(|s| {
        for start in [1u32, 4, 7] {
            let found = &mut found;
            s.spawn(move || {
                for sq in squares(start, start + 3) {
                    found.get_mut().unwrap().push(sq);
                }
            });
        }
    });
    let all = found.get_mut().unwrap();
    all.sort();
    println!("squares {:?}", all);
    println!("count {}", all.len());
    println!("sum {}", all.iter().sum::<u32>());
}
