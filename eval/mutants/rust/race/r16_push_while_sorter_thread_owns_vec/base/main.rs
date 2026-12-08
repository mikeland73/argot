use std::thread;

fn median(sorted: &[i32]) -> i32 {
    sorted[sorted.len() / 2]
}

fn main() {
    let mut readings = vec![5, 3, 9, 1, 7];
    let n = readings.len();
    let sorter = thread::spawn(move || {
        readings.sort();
        readings
    });
    println!("sorting {} readings in the background", n);
    let sorted = sorter.join().unwrap();
    println!("sorted {:?}", sorted);
    println!("median {}", median(&sorted));
    println!("min {} max {}", sorted[0], sorted[n - 1]);
    println!("range {}", sorted[n - 1] - sorted[0]);
}
