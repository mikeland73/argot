use std::io::{self, BufRead};

#[derive(Clone, Copy)]
struct Point {
    x: i64,
    y: i64,
}

impl Point {
    /// A new point; `self` is left as it was.
    fn moved(self, dx: i64, dy: i64) -> Point {
        Point { x: self.x + dx, y: self.y + dy }
    }
}

fn main() {
    let mut current = Point { x: 0, y: 0 };
    let mut saved = Point { x: 0, y: 0 };
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["move", dx, dy] => {
                let dx = dx.parse().expect("integer dx");
                let dy = dy.parse().expect("integer dy");
                current = current.moved(dx, dy);
            }
            ["save"] => saved = current, // Point is Copy: this copies the value
            ["show"] => println!("{} {}", current.x, current.y),
            ["saved"] => println!("{} {}", saved.x, saved.y),
            _ => {}
        }
    }
}
