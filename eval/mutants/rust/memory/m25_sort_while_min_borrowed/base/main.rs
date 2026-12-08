fn smallest(v: &[i32]) -> &i32 {
    let mut best = &v[0];
    for x in v {
        if x < best {
            best = x;
        }
    }
    best
}

fn main() {
    let mut temps = vec![21, 17, 30, 12, 25];
    let low = *smallest(&temps);
    let first_before = temps[0];
    temps.sort();
    temps.reverse();
    println!("lowest {}", low);
    println!("first before sort {}", first_before);
    println!("descending {:?}", temps);
    println!("spread {}", temps[0] - low);
}
