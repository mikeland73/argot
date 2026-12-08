//! `Money` to text with two decimals.

use crate::money::Money;

pub fn render(amount: Money) -> String {
    format!("{}.{:02}", amount.units(), amount.hundredths())
}
