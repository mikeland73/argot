fn main() {
    let events = [2u32, 5, 1, 9];
    let mut hits = 0u32;
    let mut calls = 0u32;
    let mut record = |n: u32| {
        hits += n;
        calls += 1;
    };
    record(events[0]);
    record(events[1]);
    record(events[2]);
    record(events[3]);
    println!("hits so far {}", hits);
    println!("calls {}", calls);
    let mean = hits / calls;
    println!("mean {}", mean);
    if mean > 3 {
        println!("busy");
    }
}
