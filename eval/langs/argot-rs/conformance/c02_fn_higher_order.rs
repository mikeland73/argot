// c02_fn_higher_order: each transform name is resolved once to a function
// value, which is then passed to the higher-order `map_each`.
//
// Argot function values may be bound, passed on and called, but not stored in
// a collection or returned (SUB010, STD001), so the composition of a pipeline
// whose length is only known at run time is carried by the recursion in
// `apply_pipeline`: stage k holds the k-th function value and hands its
// results to the stages after it. No transform is chosen per integer.
use argot_std::prelude::*;

type Transform = fn(i64) -> i64;

fn double(x: i64) -> i64 { x * 2 }
fn inc(x: i64) -> i64 { x + 1 }
fn square(x: i64) -> i64 { x * x }

fn map_each(f: Transform, xs: &[i64]) -> Vec<i64> {
    xs.iter().map(|x| f(*x)).collect()
}

/// Apply the named transforms to every element, the first name first.
fn apply_pipeline(names: &[&str], xs: Vec<i64>) -> Vec<i64> {
    match names {
        [] => xs,
        [name, rest @ ..] => {
            let f: Transform = match *name {
                "double" => double,
                "inc" => inc,
                "square" => square,
                _ => panic!("unknown transform: {}", name),
            };
            apply_pipeline(rest, map_each(f, &xs))
        }
    }
}

fn main() {
    let root = root();
    let names_line = root.console.read_line().unwrap_or_default();
    let numbers_line = root.console.read_line().unwrap_or_default();

    let names: Vec<&str> = names_line.split_whitespace().collect();
    let numbers: Vec<i64> = numbers_line
        .split_whitespace()
        .map(|word| word.parse::<i64>().expect("integer"))
        .collect();

    let results: Vec<String> = apply_pipeline(&names, numbers)
        .iter()
        .map(|x| x.to_string())
        .collect();
    root.console.println(&results.join(" "));
}
