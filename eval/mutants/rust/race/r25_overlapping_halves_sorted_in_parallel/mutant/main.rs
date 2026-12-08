use std::thread;

fn is_sorted(xs: &[i32]) -> bool {
    xs.windows(2).all(|w| w[0] <= w[1])
}

fn main() {
    let mut data = vec![9, 4, 7, 1, 8, 2, 6, 3];
    let mid = data.len() / 2;
    let lo = &mut data[..mid + 1];
    let hi = &mut data[mid..];
    thread::scope(|s| {
        s.spawn(|| lo.sort());
        s.spawn(|| hi.sort());
    });
    println!("{:?}", data);
    println!("low half sorted: {}", is_sorted(&data[..mid]));
    println!("high half sorted: {}", is_sorted(&data[mid..]));
    println!("whole sorted: {}", is_sorted(&data));
    println!("smallest {}", data[0]);
}
