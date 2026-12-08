// Prices a batch of orders in parallel; an optional audit directory gets a summary.
use argot_std::prelude::*;

fn price(qty: &u32) -> u32 {
    if *qty >= 10 { qty * 90 } else { qty * 100 }
}

fn price_all(orders: &[u32], audit: Option<&Dir>) -> Vec<u32> {
    let prices = par_map(orders, |o| { if let Some(d) = audit { let _ = d.write(&format!("entry{}", d.list().len()), &o.to_string()); } price(o) });
    if let Some(d) = audit {
        let _ = d.write("summary", &format!("{} orders", prices.len()));
    }
    prices
}

fn main() {
    let root = root();
    let mut orders: Vec<u32> = Vec::new();
    while let Some(line) = root.console.read_line() {
        if let Ok(n) = line.trim().parse::<u32>() {
            orders.push(n);
        }
    }
    if orders.is_empty() {
        orders = vec![1, 12, 3, 40];
    }
    let prices = price_all(&orders, Some(&root.dir));
    let shown: Vec<String> = prices.iter().map(|p| p.to_string()).collect();
    root.console.println(&shown.join(" "));
    root.console.println(&root.dir.list().join(","));
}
