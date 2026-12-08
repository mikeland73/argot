// c14: one stack (Vec) and one queue (VecDeque) driven by commands.
use argot_std::prelude::*;

fn show(v: Option<i64>) -> String {
    match v {
        Some(x) => x.to_string(),
        None => "empty".to_string(),
    }
}

fn main() {
    let root = root();
    let mut stack: Vec<i64> = Vec::new();
    let mut queue: VecDeque<i64> = VecDeque::new();
    while let Some(line) = root.console.read_line() {
        let mut parts = line.split_whitespace();
        let cmd = parts.next();
        let arg = parts.next().and_then(|t| t.parse::<i64>().ok());
        match (cmd, arg) {
            (Some("push"), Some(n)) => stack.push(n),
            (Some("enq"), Some(n)) => queue.push_back(n),
            (Some("pop"), _) => root.console.println(&show(stack.pop())),
            (Some("deq"), _) => root.console.println(&show(queue.pop_front())),
            _ => {}
        }
    }
}
