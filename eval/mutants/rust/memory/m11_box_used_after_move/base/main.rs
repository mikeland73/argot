struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

fn length(n: &Node) -> usize {
    match &n.next {
        Some(rest) => 1 + length(rest),
        None => 1,
    }
}

fn main() {
    let tail = Box::new(Node { val: 3, next: None });
    let tail_val = tail.val;
    let mid = Box::new(Node { val: 2, next: Some(tail) });
    let head = Node { val: 1, next: Some(mid) };
    println!("list length {}", length(&head));
    println!("head {}", head.val);
    println!("tail {}", tail_val);
}
