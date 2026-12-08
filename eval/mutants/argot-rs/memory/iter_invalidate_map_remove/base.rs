// Drops out-of-stock items from an inventory map.
use argot_std::prelude::*;
use std::collections::BTreeMap;

fn main() {
    let root = root();
    let mut stock: BTreeMap<String, u32> = BTreeMap::new();
    stock.insert(String::from("bolt"), 12);
    stock.insert(String::from("gear"), 0);
    stock.insert(String::from("nut"), 7);
    stock.insert(String::from("washer"), 0);

    let mut dead: Vec<String> = Vec::new();
    for (name, qty) in stock.iter() {
        if *qty == 0 {
            dead.push(name.clone());
        }
    }
    for name in dead.iter() {
        stock.remove(name);
    }
    for (name, qty) in stock.iter() {
        root.console.println(&format!("{} {}", name, qty));
    }
    root.console.println(&stock.len().to_string());
}
