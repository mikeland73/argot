fn smooth(xs: &[i32]) -> i32 {
    let sum: i32 = xs.iter().sum();
    sum / xs.len() as i32
}

fn main() {
    let mut samples = [4, 9, 2, 7, 5, 1];
    let window = &samples[1..4];
    let window_sum: i32 = window.iter().sum();
    let window_avg = smooth(window);
    samples[2] = 0;
    samples[5] = window_avg;
    println!("window sum {}", window.iter().sum::<i32>());
    println!("window avg {}", window_avg);
    println!("samples {:?}", samples);
    let overall = smooth(&samples);
    println!("overall {}", overall);
    println!("count {}", samples.len());
    println!("peak {}", samples.iter().max().unwrap());
}
