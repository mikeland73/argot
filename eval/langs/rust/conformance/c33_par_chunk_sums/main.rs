use std::io::{self, Read};
use std::thread;

const CHUNKS: usize = 4;

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("stdin is readable text");
    let xs: Vec<i64> = input
        .split_whitespace()
        .map(|t| t.parse().expect("an integer"))
        .collect();

    // Consecutive chunks whose sizes differ by at most one, larger ones first.
    let (base, extra) = (xs.len() / CHUNKS, xs.len() % CHUNKS);
    let mut rest = xs.as_slice();
    let mut chunks = Vec::with_capacity(CHUNKS);
    for i in 0..CHUNKS {
        let (chunk, tail) = rest.split_at(base + usize::from(i < extra));
        chunks.push(chunk);
        rest = tail;
    }

    // One scoped thread per chunk; joining in spawn order keeps chunk order.
    let sums: Vec<i64> = thread::scope(|s| {
        let tasks: Vec<_> = chunks
            .iter()
            .map(|chunk| s.spawn(move || chunk.iter().sum::<i64>()))
            .collect();
        tasks.into_iter().map(|t| t.join().expect("task panicked")).collect()
    });

    let line: Vec<String> = sums.iter().map(i64::to_string).collect();
    println!("{}", line.join(" "));
    println!("{}", sums.iter().sum::<i64>());
}
