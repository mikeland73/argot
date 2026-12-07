use crate::error::{invalid, ServiceResult};
use crate::model::{Item, Order, OrderLine, MAX_LINE_QUANTITY};

/// Longest sku the service accepts.
pub const MAX_SKU_LEN: usize = 16;

/// Upper-cases a sku and trims surrounding whitespace.
pub fn normalize_sku(raw: &str) -> String {
    raw.trim().to_ascii_uppercase()
}

/// A sku is 1 to 16 characters of A-Z, 0-9 or '-'.
pub fn validate_sku(sku: &str) -> ServiceResult<()> {
    if sku.is_empty() {
        return Err(invalid("sku is empty"));
    }
    if sku.len() > MAX_SKU_LEN {
        return Err(invalid("sku is too long"));
    }
    let ok = sku
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
    if !ok {
        return Err(invalid("sku has a forbidden character"));
    }
    Ok(())
}

/// A line quantity must be between 1 and MAX_LINE_QUANTITY.
pub fn validate_quantity(quantity: u32) -> ServiceResult<()> {
    if quantity == 0 {
        return Err(invalid("quantity is zero"));
    }
    if quantity > MAX_LINE_QUANTITY {
        return Err(invalid("quantity is too large"));
    }
    Ok(())
}

/// Strict variant used by the importer: also rejects a leading plus sign and zero.
pub fn parse_quantity_strict(raw: &str) -> ServiceResult<u32> {
    let text = raw.trim();
    if text.starts_with('+') {
        return Err(invalid("quantity has a sign"));
    }
    let quantity: u32 = text.parse().map_err(|_| invalid("quantity is not a number"))?;
    validate_quantity(quantity)?;
    Ok(quantity)
}

pub fn validate_item(item: &Item) -> ServiceResult<()> {
    validate_sku(&item.sku)?;
    if item.name.trim().is_empty() {
        return Err(invalid("item name is empty"));
    }
    if item.unit_price_cents < 0 {
        return Err(invalid("price is negative"));
    }
    Ok(())
}

pub fn validate_order_line(line: &OrderLine) -> ServiceResult<()> {
    validate_sku(&line.sku)?;
    validate_quantity(line.quantity)
}

/// An order needs a customer, at least one line, and no sku listed twice.
pub fn validate_order(order: &Order) -> ServiceResult<()> {
    if order.customer.trim().is_empty() {
        return Err(invalid("customer is empty"));
    }
    if order.lines.is_empty() {
        return Err(invalid("order has no lines"));
    }
    for (index, line) in order.lines.iter().enumerate() {
        validate_order_line(line)?;
        if order.lines[..index].iter().any(|earlier| earlier.sku == line.sku) {
            return Err(invalid("sku listed twice"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sku_rules() {
        assert!(validate_sku("AB-12").is_ok());
        assert!(validate_sku("").is_err());
        assert!(validate_sku("ab-12").is_err());
        assert!(validate_sku("ABCDEFGHIJKLMNOPQ").is_err());
        assert_eq!(normalize_sku("  ab-12 "), "AB-12");
    }

    #[test]
    fn quantity_rules() {
        assert!(validate_quantity(1).is_ok());
        assert!(validate_quantity(0).is_err());
        assert!(validate_quantity(MAX_LINE_QUANTITY + 1).is_err());
        assert_eq!(parse_quantity_strict(" 12 "), Ok(12));
        assert!(parse_quantity_strict("+12").is_err());
    }

    #[test]
    fn duplicate_sku_rejected() {
        let lines = vec![
            OrderLine { sku: "A-1".to_string(), quantity: 1 },
            OrderLine { sku: "A-1".to_string(), quantity: 2 },
        ];
        let order = Order::new(1, "ada", lines);
        assert!(validate_order(&order).is_err());
    }
}
