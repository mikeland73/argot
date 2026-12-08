fn load_scores() -> Vec<u32> {
    vec![72, 88, 95, 61]
}

fn average(v: &[u32]) -> u32 {
    let sum: u32 = v.iter().sum();
    sum / v.len() as u32
}

fn main() {
    let mut scores = load_scores();
    let first = &scores[0];
    let avg = average(&scores);
    scores.push(avg);
    scores.push(100);
    println!("first score was {}", first);
    println!("now {} scores, average {}", scores.len(), average(&scores));
    let best = scores.iter().max().unwrap();
    println!("best {}", best);
}
