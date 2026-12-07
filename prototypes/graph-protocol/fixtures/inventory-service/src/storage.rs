use std::collections::BTreeMap;

use crate::error::{ServiceError, ServiceResult};
use crate::model::{Item, Order, OrderStatus};

/// Items on hand, keyed by sku.
#[derive(Debug, Default)]
pub struct Inventory {
    items: BTreeMap<String, Item>,
}

impl Inventory {
    pub fn new() -> Inventory {
        Inventory { items: BTreeMap::new() }
    }

    /// Adds an item, or merges quantity into an existing item with the same sku.
    pub fn add_item(&mut self, item: Item) {
        match self.items.get_mut(&item.sku) {
            Some(existing) => existing.quantity += item.quantity,
            None => {
                self.items.insert(item.sku.clone(), item);
            }
        }
    }

    pub fn get(&self, sku: &str) -> Option<&Item> {
        self.items.get(sku)
    }

    pub fn remove_item(&mut self, sku: &str) -> ServiceResult<Item> {
        self.items
            .remove(sku)
            .ok_or_else(|| ServiceError::UnknownSku(sku.to_string()))
    }

    /// How many units of a sku are on hand; zero for an unknown sku.
    pub fn available(&self, sku: &str) -> u32 {
        self.get(sku).map(|item| item.quantity).unwrap_or(0)
    }

    /// Takes units out of stock for an order.
    pub fn reserve(&mut self, sku: &str, quantity: u32) -> ServiceResult<()> {
        let item = self
            .items
            .get_mut(sku)
            .ok_or_else(|| ServiceError::UnknownSku(sku.to_string()))?;
        if item.quantity < quantity {
            return Err(ServiceError::InsufficientStock {
                sku: sku.to_string(),
                wanted: quantity,
                available: item.quantity,
            });
        }
        item.quantity -= quantity;
        Ok(())
    }

    /// Puts reserved units back, for example when an order is cancelled.
    pub fn release(&mut self, sku: &str, quantity: u32) -> ServiceResult<()> {
        let item = self
            .items
            .get_mut(sku)
            .ok_or_else(|| ServiceError::UnknownSku(sku.to_string()))?;
        item.quantity += quantity;
        Ok(())
    }

    /// Number of units across every item.
    pub fn total_units(&self) -> u32 {
        self.items.values().map(|item| item.quantity).sum()
    }

    pub fn low_stock_items(&self) -> Vec<&Item> {
        self.items.values().filter(|item| item.is_low_stock()).collect()
    }

    pub fn items(&self) -> Vec<&Item> {
        self.items.values().collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Orders by id.
#[derive(Debug, Default)]
pub struct OrderBook {
    orders: BTreeMap<u64, Order>,
    last_id: u64,
}

impl OrderBook {
    pub fn new() -> OrderBook {
        OrderBook { orders: BTreeMap::new(), last_id: 0 }
    }

    /// Hands out the next unused order id.
    pub fn next_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    pub fn insert(&mut self, order: Order) {
        self.orders.insert(order.id, order);
    }

    pub fn get(&self, id: u64) -> ServiceResult<&Order> {
        self.orders.get(&id).ok_or(ServiceError::UnknownOrder(id))
    }

    fn close(&mut self, id: u64, status: OrderStatus) -> ServiceResult<&Order> {
        let order = self
            .orders
            .get_mut(&id)
            .ok_or(ServiceError::UnknownOrder(id))?;
        if !order.is_open() {
            return Err(ServiceError::OrderClosed(id));
        }
        order.status = status;
        Ok(order)
    }

    pub fn mark_fulfilled(&mut self, id: u64) -> ServiceResult<&Order> {
        self.close(id, OrderStatus::Fulfilled)
    }

    pub fn cancel(&mut self, id: u64) -> ServiceResult<&Order> {
        self.close(id, OrderStatus::Cancelled)
    }

    pub fn open_orders(&self) -> Vec<&Order> {
        self.orders.values().filter(|order| order.is_open()).collect()
    }

    pub fn orders(&self) -> Vec<&Order> {
        self.orders.values().collect()
    }

    /// Number of units across every open order.
    pub fn total_units(&self) -> u32 {
        self.open_orders().iter().map(|order| order.total_units()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::OrderLine;

    fn bolt(quantity: u32) -> Item {
        Item {
            sku: "A-1".to_string(),
            name: "bolt".to_string(),
            unit_price_cents: 25,
            quantity,
            reorder_level: 10,
        }
    }

    #[test]
    fn reserve_and_release() {
        let mut inventory = Inventory::new();
        inventory.add_item(bolt(20));
        inventory.add_item(bolt(5));
        assert_eq!(inventory.available("A-1"), 25);
        inventory.reserve("A-1", 20).unwrap();
        assert_eq!(inventory.total_units(), 5);
        assert_eq!(inventory.low_stock_items().len(), 1);
        assert!(inventory.reserve("A-1", 6).is_err());
        inventory.release("A-1", 20).unwrap();
        assert_eq!(inventory.available("A-1"), 25);
        assert!(inventory.reserve("Z-9", 1).is_err());
        assert_eq!(inventory.len(), 1);
        assert!(!inventory.is_empty());
    }

    #[test]
    fn order_book_lifecycle() {
        let mut book = OrderBook::new();
        let id = book.next_id();
        let line = OrderLine { sku: "A-1".to_string(), quantity: 3 };
        book.insert(Order::new(id, "ada", vec![line]));
        assert_eq!(book.total_units(), 3);
        assert_eq!(book.open_orders().len(), 1);
        book.mark_fulfilled(id).unwrap();
        assert_eq!(book.cancel(id), Err(ServiceError::OrderClosed(id)));
        assert_eq!(book.total_units(), 0);
        assert!(book.get(99).is_err());
    }
}
