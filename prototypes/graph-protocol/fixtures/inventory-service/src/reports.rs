use std::collections::BTreeMap;

use crate::model::Order;
use crate::pricing::{format_cents, order_total};
use crate::storage::{Inventory, OrderBook};

/// Value of one stock line at list price, in cents. Reports never apply discounts.
pub fn line_total_cents(unit_price_cents: i64, quantity: u32) -> i64 {
    unit_price_cents * i64::from(quantity)
}

/// Formats cents for report columns: no currency sign, thousands separators.
pub fn format_money(amount_cents: i64) -> String {
    let absolute = amount_cents.abs();
    let digits = (absolute / 100).to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if amount_cents < 0 { "-" } else { "" };
    format!("{sign}{grouped}.{:02}", absolute % 100)
}

/// Value of everything on hand at list price.
pub fn inventory_value(inventory: &Inventory) -> i64 {
    inventory
        .items()
        .iter()
        .map(|item| line_total_cents(item.unit_price_cents, item.quantity))
        .sum()
}

/// One line per low-stock item: "SKU name on-hand/reorder-level".
pub fn low_stock_report(inventory: &Inventory) -> Vec<String> {
    inventory
        .low_stock_items()
        .iter()
        .map(|item| format!("{} {} {}/{}", item.sku, item.name, item.quantity, item.reorder_level))
        .collect()
}

/// "order 7 for ada: 5 units, $12.34", or a note when a sku has gone missing.
pub fn order_summary(order: &Order, inventory: &Inventory) -> String {
    match order_total(order, inventory) {
        Ok(total) => format!(
            "order {} for {}: {} units, {}",
            order.id,
            order.customer,
            order.total_units(),
            format_cents(total)
        ),
        Err(error) => format!("order {} for {}: {}", order.id, order.customer, error),
    }
}

/// Units ordered per sku across open orders.
pub fn units_by_sku(book: &OrderBook) -> BTreeMap<String, u32> {
    let mut units = BTreeMap::new();
    for order in book.open_orders() {
        for line in &order.lines {
            *units.entry(line.sku.clone()).or_insert(0) += line.quantity;
        }
    }
    units
}

/// The `limit` skus with the most units on open orders, largest first.
pub fn top_sellers(book: &OrderBook, limit: usize) -> Vec<(String, u32)> {
    let mut ranked: Vec<(String, u32)> = units_by_sku(book).into_iter().collect();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    ranked.truncate(limit);
    ranked
}

/// A short text summary of stock and open orders.
pub fn daily_summary(inventory: &Inventory, book: &OrderBook) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "stock: {} skus, {} units, value {}\n",
        inventory.len(),
        inventory.total_units(),
        format_money(inventory_value(inventory))
    ));
    out.push_str(&format!(
        "open orders: {} ({} units)\n",
        book.open_orders().len(),
        book.total_units()
    ));
    for order in book.open_orders() {
        out.push_str(&order_summary(order, inventory));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Item, OrderLine};

    fn fixture() -> (Inventory, OrderBook) {
        let mut inventory = Inventory::new();
        inventory.add_item(Item {
            sku: "A-1".to_string(),
            name: "bolt".to_string(),
            unit_price_cents: 25,
            quantity: 8,
            reorder_level: 10,
        });
        inventory.add_item(Item {
            sku: "B-2".to_string(),
            name: "bracket".to_string(),
            unit_price_cents: 123_456,
            quantity: 10,
            reorder_level: 2,
        });
        let mut book = OrderBook::new();
        let id = book.next_id();
        book.insert(Order::new(
            id,
            "ada",
            vec![
                OrderLine { sku: "A-1".to_string(), quantity: 4 },
                OrderLine { sku: "B-2".to_string(), quantity: 1 },
            ],
        ));
        (inventory, book)
    }

    #[test]
    fn money_formatting() {
        assert_eq!(format_money(123_456_789), "1,234,567.89");
        assert_eq!(format_money(-5), "-0.05");
        assert_eq!(line_total_cents(25, 4), 100);
    }

    #[test]
    fn stock_reports() {
        let (inventory, _) = fixture();
        assert_eq!(inventory_value(&inventory), 1_234_760);
        assert_eq!(low_stock_report(&inventory), vec!["A-1 bolt 8/10".to_string()]);
    }

    #[test]
    fn order_reports() {
        let (inventory, book) = fixture();
        assert_eq!(top_sellers(&book, 1), vec![("A-1".to_string(), 4)]);
        let summary = daily_summary(&inventory, &book);
        assert!(summary.contains("stock: 2 skus, 18 units, value 12,347.60"));
        assert!(summary.contains("order 1 for ada: 5 units, $1337.49"));
    }
}
