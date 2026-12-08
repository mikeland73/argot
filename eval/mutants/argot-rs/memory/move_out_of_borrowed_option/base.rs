// A linked stack of integers with push and pop.
use argot_std::prelude::*;

struct Node {
    value: i32,
    next: Option<Box<Node>>,
}

struct Stack {
    head: Option<Box<Node>>,
}

fn push(stack: &mut Stack, value: i32) {
    let old = stack.head.take();
    stack.head = Some(Box::new(Node { value: value, next: old }));
}

fn pop(stack: &mut Stack) -> Option<i32> {
    let top = stack.head.take()?;
    let node = *top;
    stack.head = node.next;
    Some(node.value)
}

fn main() {
    let root = root();
    let mut stack = Stack { head: None };
    for v in [4, 8, 15].iter() {
        push(&mut stack, *v);
    }
    while let Some(v) = pop(&mut stack) {
        root.console.println(&v.to_string());
    }
}
