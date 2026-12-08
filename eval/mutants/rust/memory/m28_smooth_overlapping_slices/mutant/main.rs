fn smooth(dst: &mut [i32], src: &[i32]) {
    for (i, d) in dst.iter_mut().enumerate() {
        let a = src[i % src.len()];
        let b = src[(i + 1) % src.len()];
        *d = (*d + a + b) / 3;
    }
}

fn main() {
    let mut signal = [9, 3, 6, 12, 0, 15, 3, 6];
    let (history, window) = signal.split_at_mut(4);
    smooth(window, history);
    println!("history {:?}", history);
    println!("window {:?}", window);
    let (left, right) = signal.split_at_mut(2);
    smooth(&mut signal[..5], &signal[2..]);
    println!("signal {:?}", signal);
    println!("total {}", signal.iter().sum::<i32>());
}
