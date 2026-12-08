use std::thread;

fn main() {
    let mut ids = vec![42u32, 7, 19, 3, 28];
    let mut lookup = ids.clone();
    lookup.sort();
    let found = thread::scope(|s| {
        s.spawn(|| {
            ids.sort();
            ids.dedup();
        });
        lookup.binary_search(&19).is_ok()
    });
    println!("19 present: {}", found);
    println!("sorted ids {:?}", ids);
    println!("smallest {}", ids[0]);
    println!("largest {}", ids[ids.len() - 1]);
    if ids == lookup {
        println!("lookup table is current");
    }
}
