use std::sync::RwLock;
use std::thread;

fn main() {
    let readings = [[4u32, 9, 2], [7, 1, 8], [3, 3, 6]];
    let peaks = RwLock::new(Vec::new());
    thread::scope(|s| {
        for row in &readings {
            let peaks = &peaks;
            s.spawn(move || {
                let top = *row.iter().max().unwrap();
                let mut list = peaks.write().unwrap();
                list.push(top);
            });
        }
    });
    let mut list = peaks.into_inner().unwrap();
    list.sort();
    println!("peaks {:?}", list);
    println!("highest {}", list.last().unwrap());
    println!("rows {}", readings.len());
}
