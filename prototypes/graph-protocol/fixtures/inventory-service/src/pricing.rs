use crate::error::{ServiceError, ServiceResult};
use crate::model::Order;
use crate::storage::Inventory;

/// Sales tax in basis points (825 = 8.25%).
pub const TAX_BASIS_POINTS: i64 = 825;

/// Price of one order line before discounts, in cents.
pub fn line_total(unit_price_cents: i64, quantity: u32) -> i64 {
    unit_price_cents * i64::from(quantity)
}

/// Discount by quantity: 5% from 10 units, 10% from 50, 15% from 200.
pub fn bulk_discount_percent(quantity: u32) -> u32 {
    if quantity >= 200 {
        15
    } else if quantity >= 50 {
        10
    } else if quantity >= 10 {
        5
    } else {
        0
    }
}

/// Takes a whole percentage off an amount, rounding the discount down.
pub fn apply_discount(amount_cents: i64, percent: u32) -> i64 {
    amount_cents - amount_cents * i64::from(percent) / 100
}

/// Sum of discounted line totals for an order.
pub fn order_subtotal(order: &Order, inventory: &Inventory) -> ServiceResult<i64> {
    let mut subtotal = 0;
    for line in &order.lines {
        let item = inventory
            .get(&line.sku)
            .ok_or_else(|| ServiceError::UnknownSku(line.sku.clone()))?;
        let gross = line_total(item.unit_price_cents, line.quantity);
        subtotal += apply_discount(gross, bulk_discount_percent(line.quantity));
    }
    Ok(subtotal)
}

/// Tax on an amount, rounded half up to the nearest cent.
pub fn tax_cents(amount_cents: i64) -> i64 {
    (amount_cents * TAX_BASIS_POINTS + 5_000) / 10_000
}

/// Subtotal plus tax.
pub fn order_total(order: &Order, inventory: &Inventory) -> ServiceResult<i64> {
    let subtotal = order_subtotal(order, inventory)?;
    Ok(subtotal + tax_cents(subtotal))
}

/// Formats cents as dollars, for example 1250 -> "$12.50".
pub fn format_cents(amount_cents: i64) -> String {
    let sign = if amount_cents < 0 { "-" } else { "" };
    let absolute = amount_cents.abs();
    format!("{sign}${}.{:02}", absolute / 100, absolute % 100)
}

/// A rule that adjusts an order subtotal.
pub trait PriceRule {
    fn adjust(&self, subtotal_cents: i64, order: &Order) -> i64;
}

/// Takes a percentage off orders with at least `min_units` units.
pub struct VolumeRule {
    pub min_units: u32,
    pub percent: u32,
}

impl PriceRule for VolumeRule {
    fn adjust(&self, subtotal_cents: i64, order: &Order) -> i64 {
        if order.total_units() >= self.min_units {
            apply_discount(subtotal_cents, self.percent)
        } else {
            subtotal_cents
        }
    }
}

/// Takes a fixed amount off for a named customer, never below zero.
pub struct LoyaltyRule {
    pub customer: String,
    pub credit_cents: i64,
}

impl PriceRule for LoyaltyRule {
    fn adjust(&self, subtotal_cents: i64, order: &Order) -> i64 {
        if order.customer == self.customer {
            (subtotal_cents - self.credit_cents).max(0)
        } else {
            subtotal_cents
        }
    }
}

/// Applies rules in order to a subtotal.
pub fn apply_rules(subtotal_cents: i64, order: &Order, rules: &[&dyn PriceRule]) -> i64 {
    let mut amount = subtotal_cents;
    for rule in rules {
        amount = rule.adjust(amount, order);
    }
    amount
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Item, OrderLine};

    fn stocked() -> Inventory {
        let mut inventory = Inventory::new();
        inventory.add_item(Item {
            sku: "A-1".to_string(),
            name: "bolt".to_string(),
            unit_price_cents: 25,
            quantity: 1000,
            reorder_level: 10,
        });
        inventory
    }

    fn order_of(quantity: u32) -> Order {
        Order::new(1, "ada", vec![OrderLine { sku: "A-1".to_string(), quantity }])
    }

    #[test]
    fn totals_and_discounts() {
        assert_eq!(line_total(25, 4), 100);
        assert_eq!(bulk_discount_percent(9), 0);
        assert_eq!(bulk_discount_percent(50), 10);
        assert_eq!(apply_discount(1000, 15), 850);
        assert_eq!(order_subtotal(&order_of(100), &stocked()), Ok(2250));
    }

    #[test]
    fn tax_and_format() {
        assert_eq!(tax_cents(2250), 186);
        assert_eq!(order_total(&order_of(100), &stocked()), Ok(2436));
        assert_eq!(format_cents(2436), "$24.36");
        assert_eq!(format_cents(-5), "-$0.05");
    }

    #[test]
    fn rules_apply_in_order() {
        let volume = VolumeRule { min_units: 10, percent: 10 };
        let loyalty = LoyaltyRule { customer: "ada".to_string(), credit_cents: 100 };
        let order = order_of(20);
        assert_eq!(apply_rules(1000, &order, &[&volume, &loyalty]), 800);
        assert_eq!(apply_rules(50, &order, &[&loyalty]), 0);
    }
}
