// Validates order lines; problems are returned as data and printed by main.
use argot_std::prelude::*;

#[derive(Debug)]
struct Order {
    sku: String,
    qty: u32,
}

fn validate(orders: &[Order], warnings: &mut Vec<String>) -> u32 {
    let mut total = 0u32;
    for o in orders {
        if o.qty == 0 {
            warnings.push(format!("zero quantity for {}", o.sku));
            continue;
        }
        if o.sku.len() != 4 {
            warnings.push(format!("odd sku {:?}", o));
        }
        total = total.saturating_add(o.qty);
    }
    total
}

fn main() {
    let root = root();
    let orders = vec![
        Order { sku: String::from("A100"), qty: 3 },
        Order { sku: String::from("B7"), qty: 1 },
        Order { sku: String::from("C300"), qty: 0 },
    ];
    let mut warnings = Vec::new();
    let total = validate(&orders, &mut warnings);
    for w in &warnings {
        root.console.println(&format!("warn: {}", w));
    }
    root.console.println(&format!("total {}", total));
}
