// c06_rec_point_update: a point record with value semantics. `moved` returns a
// new point; saving copies the current one.
use argot_std::prelude::*;

#[derive(Clone, Copy)]
struct Point {
    x: i64,
    y: i64,
}

impl Point {
    fn moved(self, dx: i64, dy: i64) -> Point {
        Point { x: self.x + dx, y: self.y + dy }
    }

    fn show(self) -> String {
        format!("{} {}", self.x, self.y)
    }
}

fn main() {
    let root = root();
    let mut current = Point { x: 0, y: 0 };
    let mut saved = Point { x: 0, y: 0 };
    while let Some(line) = root.console.read_line() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["move", dx, dy] => {
                let dx: i64 = dx.parse().expect("integer dx");
                let dy: i64 = dy.parse().expect("integer dy");
                current = current.moved(dx, dy);
            }
            ["save"] => saved = current,
            ["show"] => root.console.println(&current.show()),
            ["saved"] => root.console.println(&saved.show()),
            _ => {}
        }
    }
}
