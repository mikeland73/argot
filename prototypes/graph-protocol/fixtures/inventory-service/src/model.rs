/// Largest quantity accepted on one order line.
pub const MAX_LINE_QUANTITY: u32 = 10_000;

/// A stock keeping unit held in the inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub sku: String,
    pub name: String,
    pub unit_price_cents: i64,
    pub quantity: u32,
    pub reorder_level: u32,
}

impl Item {
    /// True when the quantity on hand is at or below the reorder level.
    pub fn is_low_stock(&self) -> bool {
        self.quantity <= self.reorder_level
    }

    /// Value of the stock on hand, in cents.
    pub fn stock_value_cents(&self) -> i64 {
        self.unit_price_cents * i64::from(self.quantity)
    }
}

/// One line of an order: a sku and how many units of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderLine {
    pub sku: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    Open,
    Fulfilled,
    Cancelled,
}

/// A customer order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub id: u64,
    pub customer: String,
    pub lines: Vec<OrderLine>,
    pub status: OrderStatus,
}

impl Order {
    pub fn new(id: u64, customer: &str, lines: Vec<OrderLine>) -> Order {
        Order {
            id,
            customer: customer.to_string(),
            lines,
            status: OrderStatus::Open,
        }
    }

    /// Number of units across all lines.
    pub fn total_units(&self) -> u32 {
        self.lines.iter().map(|line| line.quantity).sum()
    }

    pub fn is_open(&self) -> bool {
        self.status == OrderStatus::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_counts_units() {
        let order = Order::new(
            1,
            "ada",
            vec![
                OrderLine { sku: "A-1".to_string(), quantity: 2 },
                OrderLine { sku: "B-2".to_string(), quantity: 5 },
            ],
        );
        assert_eq!(order.total_units(), 7);
        assert!(order.is_open());
    }

    #[test]
    fn low_stock_is_inclusive() {
        let item = Item {
            sku: "A-1".to_string(),
            name: "bolt".to_string(),
            unit_price_cents: 25,
            quantity: 5,
            reorder_level: 5,
        };
        assert!(item.is_low_stock());
        assert_eq!(item.stock_value_cents(), 125);
    }
}
