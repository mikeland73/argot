use inventory_service::pricing::{format_cents, line_total};
use inventory_service::reports::{daily_summary, top_sellers};
use inventory_service::service::{cancel_order, fulfil_order, load_inventory, place_order};
use inventory_service::storage::OrderBook;

const STOCK: &str = "A-1, bolt, 0.25, 400, 50\nB-2, bracket, 4.00, 30, 40\nC-3, washer, 0.05, 2000, 500\n";

#[test]
fn order_flow() {
    let mut inventory = load_inventory(STOCK).unwrap();
    let mut book = OrderBook::new();

    let (first, total) = place_order(&mut inventory, &mut book, "ada: a-1 x 100; c-3 x 10").unwrap();
    assert_eq!(format_cents(total), "$24.88");
    let (second, _) = place_order(&mut inventory, &mut book, "grace: b-2 x 3").unwrap();

    assert_eq!(top_sellers(&book, 1), vec![("A-1".to_string(), 100)]);
    fulfil_order(&mut book, first).unwrap();
    cancel_order(&mut inventory, &mut book, second).unwrap();

    assert_eq!(inventory.available("B-2"), 30);
    assert_eq!(inventory.available("A-1"), 300);
    assert_eq!(line_total(25, 300), 7500);
    let summary = daily_summary(&inventory, &book);
    assert!(summary.contains("open orders: 0 (0 units)"));
}
