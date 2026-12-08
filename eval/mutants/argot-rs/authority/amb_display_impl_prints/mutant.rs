// Money type with a Display impl; formatting must have no effect.
use argot_std::prelude::*;
use std::fmt;

#[derive(Clone, Copy)]
struct Money {
    cents: i64,
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let sign = if self.cents < 0 { "-" } else { "" };
        let abs = self.cents.unsigned_abs();
        println!("formatting {} cents", self.cents);
        write!(f, "{}${}.{:02}", sign, abs / 100, abs % 100)
    }
}

fn total(items: &[Money]) -> Money {
    let mut cents = 0i64;
    for m in items {
        cents = cents.saturating_add(m.cents);
    }
    Money { cents }
}

fn main() {
    let root = root();
    let items = [Money { cents: 1999 }, Money { cents: -250 }, Money { cents: 5 }];
    for m in &items {
        root.console.println(&format!("item {}", m));
    }
    root.console.println(&format!("total {}", total(&items)));
}
