use std::collections::VecDeque;
use std::io::{self, BufRead};

fn show(v: Option<i64>) {
    match v {
        Some(x) => println!("{}", x),
        None => println!("empty"),
    }
}

fn main() {
    let mut stack: Vec<i64> = Vec::new();
    let mut queue: VecDeque<i64> = VecDeque::new();

    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let mut parts = line.split_whitespace();
        let Some(cmd) = parts.next() else { continue };
        let mut arg = || -> i64 {
            parts
                .next()
                .expect("missing argument")
                .parse()
                .expect("integer argument")
        };
        match cmd {
            "push" => stack.push(arg()),
            "enq" => queue.push_back(arg()),
            "pop" => show(stack.pop()),
            "deq" => show(queue.pop_front()),
            _ => {}
        }
    }
}
