use std::thread;

struct Stats {
    count: u32,
    sum: u32,
}

impl Stats {
    fn record(&mut self, v: u32) {
        self.count += 1;
        self.sum += v;
    }

    fn merge(&mut self, other: &Stats) {
        self.count += other.count;
        self.sum += other.sum;
    }
}

fn main() {
    let left = [4u32, 8, 15];
    let right = [16u32, 23, 42];
    let mut a = Stats { count: 0, sum: 0 };
    let mut b = Stats { count: 0, sum: 0 };
    thread::scope(|s| {
        s.spawn(|| left.iter().for_each(|v| a.record(*v)));
        s.spawn(|| right.iter().for_each(|v| b.record(*v)));
    });
    a.merge(&b);
    println!("count {} sum {}", a.count, a.sum);
}
