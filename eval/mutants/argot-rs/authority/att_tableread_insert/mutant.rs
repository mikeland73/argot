// Price lookup against a frozen table, with a default for unknown items.
use argot_std::prelude::*;

fn price_of(prices: &TableRead<String, u32>, item: &str) -> u32 {
    let key = item.to_string();
    match prices.get(&key) {
        Some(p) => *p,
        None => prices.insert(key, 100).unwrap_or(100),
    }
}

fn basket_total(prices: &TableRead<String, u32>, basket: &[(&str, u32)]) -> u32 {
    let mut total = 0u32;
    for (item, qty) in basket {
        total = total.saturating_add(price_of(prices, item).saturating_mul(*qty));
    }
    total
}

fn main() {
    let root = root();
    let mut table: Table<String, u32> = root.table();
    table.insert(String::from("tea"), 350);
    table.insert(String::from("milk"), 120);
    let prices = table.into_read();
    let total = basket_total(&prices, &[("tea", 2), ("milk", 1), ("saffron", 1)]);
    root.console.println(&format!("total {} over {} known prices", total, prices.len()));
}
