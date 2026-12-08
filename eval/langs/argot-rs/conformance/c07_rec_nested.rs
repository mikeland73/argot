// c07_rec_nested: a rectangle record made of two point records.
use argot_std::prelude::*;

#[derive(Clone, Copy)]
struct Point {
    x: i64,
    y: i64,
}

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
    fn area(self) -> i64 {
        (self.a.x - self.b.x).abs() * (self.a.y - self.b.y).abs()
    }

    fn shifted(self, dx: i64, dy: i64) -> Rect {
        Rect { a: self.a.shifted(dx, dy), b: self.b.shifted(dx, dy) }
    }
}

fn parse_line(line: &str) -> Option<(Rect, i64, i64)> {
    let mut v: Vec<i64> = Vec::new();
    for word in line.split_whitespace() {
        v.push(word.parse::<i64>().ok()?);
    }
    match v.as_slice() {
        [x1, y1, x2, y2, dx, dy] => {
            let rect = Rect { a: Point { x: *x1, y: *y1 }, b: Point { x: *x2, y: *y2 } };
            Some((rect, *dx, *dy))
        }
        _ => None,
    }
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        let (rect, dx, dy) = match parse_line(&line) {
            Some(parsed) => parsed,
            None => panic!("expected six integers: {}", line),
        };
        let t = rect.shifted(dx, dy);
        root.console.println(&format!("{} {} {} {} {}", rect.area(), t.a.x, t.a.y, t.b.x, t.b.y));
    }
}
