// c30: main module.  The buffer and its eviction live in `bounded`
// (bounded.rs); only `new`, `push`, `len` and `total` are visible here.
mod bounded;

use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .expect("stdin is not valid UTF-8");
    let mut tokens = input.split_whitespace();
    let capacity: usize = tokens
        .next()
        .expect("the first line is the capacity")
        .parse()
        .expect("the capacity is a non-negative integer");
    let mut buf = bounded::new(capacity);
    for t in tokens {
        buf.push(t.parse().expect("not an integer"));
        println!("{} {}", buf.len(), buf.total());
    }
}
