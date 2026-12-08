use std::io::{self, BufRead};

#[derive(Clone, Copy)]
struct Point {
    x: i64,
    y: i64,
}

/// A rectangle given by two opposite corners, in the order they were given.
#[derive(Clone, Copy)]
struct Rect {
    a: Point,
    b: Point,
}

impl Point {
    fn shifted(self, dx: i64, dy: i64) -> Point {
        Point { x: self.x + dx, y: self.y + dy }
    }
}

impl Rect {
    fn area(&self) -> i64 {
        (self.a.x - self.b.x).abs() * (self.a.y - self.b.y).abs()
    }

    fn shifted(&self, dx: i64, dy: i64) -> Rect {
        Rect { a: self.a.shifted(dx, dy), b: self.b.shifted(dx, dy) }
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let v: Vec<i64> = line
            .split_whitespace()
            .map(|t| t.parse().expect("integer"))
            .collect();
        let [x1, y1, x2, y2, dx, dy] = v[..] else {
            panic!("expected six integers: {line}");
        };
        let rect = Rect { a: Point { x: x1, y: y1 }, b: Point { x: x2, y: y2 } };
        let t = rect.shifted(dx, dy);
        println!("{} {} {} {} {}", rect.area(), t.a.x, t.a.y, t.b.x, t.b.y);
    }
}
