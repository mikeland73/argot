fn total(ws: &[f64]) -> f64 {
    let mut t = 0.0;
    for w in ws {
        t += *w;
    }
    t
}

fn main() {
    let mut weights = vec![2.0, 4.0, 6.0, 8.0];
    let scale = weights[0];
    for w in weights.iter_mut() {
        *w /= weights[0];
    }
    println!("normalised {:?}", weights);
    println!("total {}", total(&weights));
    let heaviest = weights.iter().cloned().fold(0.0, f64::max);
    println!("heaviest {}", heaviest);
    println!("count {}", weights.len());
}
