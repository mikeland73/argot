use crate::error::{parse_error, ServiceResult};
use crate::model::{Item, Order, OrderLine};
use crate::validate::normalize_sku;

/// Splits a record on a separator and trims every field.
pub fn split_fields(line: &str, separator: char) -> Vec<&str> {
    line.split(separator).map(|field| field.trim()).collect()
}

/// Parses a quantity; tolerant of surrounding whitespace and a leading plus.
pub fn parse_quantity(raw: &str) -> ServiceResult<u32> {
    let text = raw.trim().trim_start_matches('+');
    text.parse::<u32>().map_err(|_| parse_error("quantity", raw))
}

/// Parses a decimal price such as "12.50" or "7" into cents.
pub fn parse_price_cents(raw: &str) -> ServiceResult<i64> {
    let text = raw.trim();
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (text, ""),
    };
    if whole.is_empty() || fraction.len() > 2 {
        return Err(parse_error("price", raw));
    }
    let whole: i64 = whole.parse().map_err(|_| parse_error("price", raw))?;
    let mut cents: i64 = 0;
    if !fraction.is_empty() {
        cents = fraction.parse().map_err(|_| parse_error("price", raw))?;
        if fraction.len() == 1 {
            cents *= 10;
        }
    }
    Ok(whole * 100 + cents)
}

pub fn parse_sku(raw: &str) -> ServiceResult<String> {
    let sku = normalize_sku(raw);
    if sku.is_empty() {
        return Err(parse_error("sku", raw));
    }
    Ok(sku)
}

/// Parses "SKU,name,price,quantity,reorder_level".
pub fn parse_item_record(line: &str) -> ServiceResult<Item> {
    let fields = split_fields(line, ',');
    if fields.len() != 5 {
        return Err(parse_error("item record", line));
    }
    Ok(Item {
        sku: parse_sku(fields[0])?,
        name: fields[1].to_string(),
        unit_price_cents: parse_price_cents(fields[2])?,
        quantity: parse_quantity(fields[3])?,
        reorder_level: parse_quantity(fields[4])?,
    })
}

/// Parses "SKU x QUANTITY", for example "AB-12 x 3".
pub fn parse_order_line(text: &str) -> ServiceResult<OrderLine> {
    let fields = split_fields(text, 'x');
    if fields.len() != 2 {
        return Err(parse_error("order line", text));
    }
    Ok(OrderLine {
        sku: parse_sku(fields[0])?,
        quantity: parse_quantity(fields[1])?,
    })
}

/// Parses "customer: SKU x N; SKU x N" into an order with the given id.
pub fn parse_order(id: u64, text: &str) -> ServiceResult<Order> {
    let (customer, rest) = match text.split_once(':') {
        Some(parts) => parts,
        None => return Err(parse_error("order", text)),
    };
    let mut lines = Vec::new();
    for part in rest.split(';') {
        if part.trim().is_empty() {
            continue;
        }
        lines.push(parse_order_line(part)?);
    }
    Ok(Order::new(id, customer.trim(), lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        assert_eq!(parse_price_cents("12.50"), Ok(1250));
        assert_eq!(parse_price_cents("7"), Ok(700));
        assert_eq!(parse_price_cents("0.5"), Ok(50));
        assert!(parse_price_cents("1.234").is_err());
        assert!(parse_price_cents(".5").is_err());
    }

    #[test]
    fn item_record() {
        let item = parse_item_record("ab-12, Hex bolt, 0.25, 400, 50").unwrap();
        assert_eq!(item.sku, "AB-12");
        assert_eq!(item.unit_price_cents, 25);
        assert_eq!(item.quantity, 400);
        assert!(parse_item_record("ab-12, Hex bolt").is_err());
    }

    #[test]
    fn order_text() {
        let order = parse_order(7, "ada: ab-12 x 3; cd-34 x +2;").unwrap();
        assert_eq!(order.id, 7);
        assert_eq!(order.customer, "ada");
        assert_eq!(order.lines.len(), 2);
        assert_eq!(order.lines[1].quantity, 2);
        assert_eq!(split_fields("a | b", '|'), vec!["a", "b"]);
    }
}
