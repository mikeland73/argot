// c08_sum_shape_area: one sum type with three variants; twice the area by match.
use argot_std::prelude::*;

enum Shape {
    Square(i64),
    Rect(i64, i64),
    RightTriangle(i64, i64),
}

fn parse_shape(line: &str) -> Option<Shape> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.as_slice() {
        ["square", s] => Some(Shape::Square(s.parse().ok()?)),
        ["rect", w, h] => Some(Shape::Rect(w.parse().ok()?, h.parse().ok()?)),
        ["right_triangle", a, b] => Some(Shape::RightTriangle(a.parse().ok()?, b.parse().ok()?)),
        _ => None,
    }
}

fn twice_area(shape: &Shape) -> i64 {
    match shape {
        Shape::Square(s) => 2 * s * s,
        Shape::Rect(w, h) => 2 * w * h,
        Shape::RightTriangle(a, b) => a * b,
    }
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match parse_shape(&line) {
            Some(shape) => root.console.println(&twice_area(&shape).to_string()),
            None => root.console.println("unknown shape"),
        }
    }
}
