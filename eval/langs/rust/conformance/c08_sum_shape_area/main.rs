use std::io::{self, BufRead};

enum Shape {
    Square(i64),
    Rect(i64, i64),
    RightTriangle(i64, i64),
}

fn parse(line: &str) -> Option<Shape> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let num = |t: &str| t.parse::<i64>().expect("integer");
    match parts.as_slice() {
        ["square", s] => Some(Shape::Square(num(s))),
        ["rect", w, h] => Some(Shape::Rect(num(w), num(h))),
        ["right_triangle", a, b] => Some(Shape::RightTriangle(num(a), num(b))),
        _ => None,
    }
}

fn twice_area(shape: &Shape) -> i64 {
    match *shape {
        Shape::Square(s) => 2 * s * s,
        Shape::Rect(w, h) => 2 * w * h,
        Shape::RightTriangle(a, b) => a * b,
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        match parse(&line) {
            Some(shape) => println!("{}", twice_area(&shape)),
            None => println!("unknown shape"),
        }
    }
}
