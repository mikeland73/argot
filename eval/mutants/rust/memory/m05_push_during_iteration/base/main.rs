fn describe(queue: &[u32]) -> String {
    let parts: Vec<String> = queue.iter().map(|j| j.to_string()).collect();
    parts.join(",")
}

fn main() {
    let mut queue = vec![3u32, 8, 5, 12];
    let mut extra: Vec<u32> = Vec::new();
    for job in queue.iter() {
        if *job > 4 {
            extra.push(*job / 2);
        }
    }
    queue.extend(extra.iter());
    println!("queue: {}", describe(&queue));
    println!("added {}", extra.len());
    let longest = queue.iter().max().unwrap();
    println!("longest job {}", longest);
    println!("jobs {}", queue.len());
}
