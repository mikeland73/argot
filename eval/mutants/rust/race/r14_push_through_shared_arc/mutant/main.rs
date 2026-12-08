use std::sync::Arc;
use std::thread;

fn main() {
    let routes = Arc::new(vec![
        String::from("/"),
        String::from("/health"),
        String::from("/api/v1/users"),
    ]);
    let mut handles = Vec::new();
    for id in 0..3usize {
        let routes = Arc::clone(&routes);
        handles.push(thread::spawn(move || {
            routes.push(format!("/worker/{}", id));
            let longest = routes.iter().map(|r| r.len()).max().unwrap();
            longest + id
        }));
    }
    let scores: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    println!("scores {:?}", scores);
    println!("{} routes", routes.len());
}
