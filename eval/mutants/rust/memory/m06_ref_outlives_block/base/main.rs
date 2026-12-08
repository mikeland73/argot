fn main() {
    let readings = vec![18, 22, 250, 19, 31, 27];
    let limit = 100;
    let hottest;
    let kept;
    {
        let filtered: Vec<i32> = readings
            .iter()
            .copied()
            .filter(|r| *r < limit)
            .collect();
        kept = filtered.len();
        hottest = *filtered.iter().max().unwrap();
    }
    println!("kept {} of {} readings", kept, readings.len());
    println!("hottest plausible reading: {}", hottest);
    println!("squared: {}", hottest.pow(2));
    println!("limit was {}", limit);
    println!("dropped {}", readings.len() - kept);
}
