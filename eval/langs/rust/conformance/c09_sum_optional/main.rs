use std::collections::HashMap;
use std::io::{self, Read};

/// `Some(value)` if the key is present (the value may be empty), else `None`.
fn lookup<'a>(table: &HashMap<&str, &'a str>, key: &str) -> Option<&'a str> {
    table.get(key).copied()
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("read stdin");
    let mut lines = input.split('\n');

    let table: HashMap<&str, &str> = lines
        .next()
        .unwrap_or("")
        .split_whitespace()
        .map(|kv| kv.split_once('=').expect("key=value"))
        .collect();

    for key in lines.filter(|k| !k.is_empty()) {
        match lookup(&table, key) {
            Some(value) => println!("{value}"),
            None => println!("none"),
        }
    }
}
