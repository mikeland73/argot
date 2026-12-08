use std::io::{self, Read};
use std::thread;

fn digit_square_sum(number: &str) -> u32 {
    number
        .chars()
        .map(|c| c.to_digit(10).expect("a decimal digit"))
        .map(|d| d * d)
        .sum()
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("stdin is readable text");
    let numbers: Vec<&str> = input.split_whitespace().collect();

    // One scoped thread per number; joining in spawn order keeps input order.
    let results: Vec<u32> = thread::scope(|s| {
        let tasks: Vec<_> = numbers
            .iter()
            .map(|&n| s.spawn(move || digit_square_sum(n)))
            .collect();
        tasks.into_iter().map(|t| t.join().expect("task panicked")).collect()
    });

    for r in results {
        println!("{r}");
    }
}
