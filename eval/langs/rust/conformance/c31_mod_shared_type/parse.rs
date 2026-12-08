//! Text such as `12.05` to `Money`.

use crate::money::Money;

pub fn parse(text: &str) -> Option<Money> {
    let (units, hundredths) = text.split_once('.')?;
    if hundredths.len() != 2 {
        return None;
    }
    Money::new(units.parse().ok()?, hundredths.parse().ok()?)
}
