use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");

    let mut xs: Vec<i64> = input
        .split_whitespace()
        .map(|t| t.parse().expect("integer"))
        .collect();
    let total = xs.len();

    xs.sort_unstable();
    xs.dedup();

    let line: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
    println!("{}", line.join(" "));
    println!("{}", total - xs.len());
}
