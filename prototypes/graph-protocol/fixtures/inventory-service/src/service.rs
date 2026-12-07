use crate::error::ServiceResult;
use crate::parse::{parse_item_record, parse_order};
use crate::pricing::order_total;
use crate::storage::{Inventory, OrderBook};
use crate::validate::{validate_item, validate_order};

/// Loads one item per non-empty line; lines starting with '#' are comments.
pub fn load_inventory(text: &str) -> ServiceResult<Inventory> {
    let mut inventory = Inventory::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let item = parse_item_record(line)?;
        validate_item(&item)?;
        inventory.add_item(item);
    }
    Ok(inventory)
}

/// Reserves stock for every line; on failure releases what was already reserved.
fn reserve_lines(inventory: &mut Inventory, lines: &[(String, u32)]) -> ServiceResult<()> {
    for (index, (sku, quantity)) in lines.iter().enumerate() {
        if let Err(error) = inventory.reserve(sku, *quantity) {
            for (done_sku, done_quantity) in &lines[..index] {
                inventory.release(done_sku, *done_quantity)?;
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Parses, validates, reserves stock for and records an order. Returns (id, total in cents).
pub fn place_order(
    inventory: &mut Inventory,
    book: &mut OrderBook,
    text: &str,
) -> ServiceResult<(u64, i64)> {
    let id = book.next_id();
    let order = parse_order(id, text)?;
    validate_order(&order)?;
    let total = order_total(&order, inventory)?;
    let lines: Vec<(String, u32)> = order
        .lines
        .iter()
        .map(|line| (line.sku.clone(), line.quantity))
        .collect();
    reserve_lines(inventory, &lines)?;
    book.insert(order);
    Ok((id, total))
}

/// Marks an order fulfilled. Stock was already taken when the order was placed.
pub fn fulfil_order(book: &mut OrderBook, id: u64) -> ServiceResult<()> {
    book.mark_fulfilled(id)?;
    Ok(())
}

/// Cancels an open order and returns its units to stock.
pub fn cancel_order(inventory: &mut Inventory, book: &mut OrderBook, id: u64) -> ServiceResult<()> {
    let order = book.cancel(id)?.clone();
    for line in &order.lines {
        inventory.release(&line.sku, line.quantity)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ServiceError;

    const STOCK: &str = "# sku, name, price, quantity, reorder level\nA-1, bolt, 0.25, 100, 10\nB-2, bracket, 4.00, 5, 2\n";

    #[test]
    fn loads_stock() {
        let inventory = load_inventory(STOCK).unwrap();
        assert_eq!(inventory.len(), 2);
        assert_eq!(inventory.total_units(), 105);
        assert!(load_inventory("A-1, bolt, x, 1, 1").is_err());
    }

    #[test]
    fn place_and_cancel() {
        let mut inventory = load_inventory(STOCK).unwrap();
        let mut book = OrderBook::new();
        let (id, total) = place_order(&mut inventory, &mut book, "ada: a-1 x 20; b-2 x 1").unwrap();
        assert_eq!(total, 947);
        assert_eq!(inventory.available("A-1"), 80);
        cancel_order(&mut inventory, &mut book, id).unwrap();
        assert_eq!(inventory.available("A-1"), 100);
        assert_eq!(fulfil_order(&mut book, id), Err(ServiceError::OrderClosed(id)));
    }

    #[test]
    fn failed_reservation_releases_stock() {
        let mut inventory = load_inventory(STOCK).unwrap();
        let mut book = OrderBook::new();
        let result = place_order(&mut inventory, &mut book, "ada: a-1 x 20; b-2 x 6");
        assert!(matches!(result, Err(ServiceError::InsufficientStock { .. })));
        assert_eq!(inventory.available("A-1"), 100);
        assert!(book.orders().is_empty());
    }
}
