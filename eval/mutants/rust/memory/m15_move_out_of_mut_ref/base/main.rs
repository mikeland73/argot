struct Frame {
    val: i32,
    below: Option<Box<Frame>>,
}

struct Stack {
    top: Option<Box<Frame>>,
    depth: usize,
}

impl Stack {
    fn push(&mut self, val: i32) {
        let below = self.top.take();
        self.top = Some(Box::new(Frame { val, below }));
        self.depth += 1;
    }

    fn pop(&mut self) -> Option<i32> {
        let frame = self.top.take()?;
        self.top = frame.below;
        self.depth -= 1;
        Some(frame.val)
    }
}

fn main() {
    let mut st = Stack { top: None, depth: 0 };
    for v in [10, 20, 30] {
        st.push(v);
    }
    println!("popped {:?}", st.pop());
    println!("popped {:?}", st.pop());
    println!("depth {}", st.depth);
}
