// Display for a user type, write! into a String, char handling, trapping
// operations used legally (trap is an effect, not an error).
// expect: ACCEPT
use argot_std::prelude::*;
use std::fmt;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Point { x: i64, y: i64 }

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

fn render(points: &[Point]) -> String {
    let mut out = String::new();
    for (i, p) in points.iter().enumerate() {
        if i > 0 { out.push_str(" -> "); }
        let _ = write!(out, "{}", p);
    }
    out
}

fn manhattan(a: Point, b: Point) -> i64 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

fn initials(name: &str) -> String {
    name.split(' ').filter_map(|w| w.chars().next()).map(|c| c.to_ascii_uppercase()).collect()
}

fn middle(xs: &[u64]) -> u64 {
    xs[xs.len() / 2]
}

fn tail(s: &str) -> &str {
    &s[1..]
}

fn main() {
    let root = root();
    let pts = [Point { x: 1, y: 2 }, Point::default(), Point { x: -3, y: 4 }];
    let mut sorted = pts.to_vec();
    sorted.sort();
    root.console.println(&render(&sorted));
    root.console.println(&format!("{} {} {} {}", manhattan(pts[0], pts[2]), initials("ada lovelace"), middle(&[1, 2, 3]), tail("xyz")));
}
