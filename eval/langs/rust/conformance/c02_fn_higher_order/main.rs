use std::io::{self, Read};

type Transform = fn(i64) -> i64;

fn double(x: i64) -> i64 {
    x * 2
}

fn inc(x: i64) -> i64 {
    x + 1
}

fn square(x: i64) -> i64 {
    x * x
}

/// Looks a transform up by name; the result is a plain function value.
fn transform(name: &str) -> Transform {
    match name {
        "double" => double,
        "inc" => inc,
        "square" => square,
        other => panic!("unknown transform {other}"),
    }
}

/// Composes the transforms into one function; the first is applied first.
fn compose(fs: Vec<Transform>) -> impl Fn(i64) -> i64 {
    move |x| fs.iter().fold(x, |acc, f| f(acc))
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");
    let mut lines = input.split('\n');
    let names = lines.next().unwrap_or("");
    let numbers = lines.next().unwrap_or("");

    let f = compose(names.split_whitespace().map(transform).collect());
    let out: Vec<String> = numbers
        .split_whitespace()
        .map(|t| f(t.parse::<i64>().expect("integer")).to_string())
        .collect();
    println!("{}", out.join(" "));
}
