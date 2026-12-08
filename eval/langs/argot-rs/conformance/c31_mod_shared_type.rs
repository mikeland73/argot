// c31: three modules sharing one amount type; main sums the amounts on stdin.
use argot_std::prelude::*;

mod money {
    /// A non-negative amount: whole units and hundredths (0..=99).
    #[derive(Clone, Copy)]
    pub struct Amount {
        units: u64,
        hundredths: u64,
    }

    impl Amount {
        pub const ZERO: Amount = Amount { units: 0, hundredths: 0 };

        /// Builds an amount, carrying hundredths above 99 into the units.
        pub fn new(units: u64, hundredths: u64) -> Amount {
            Amount { units: units + hundredths / 100, hundredths: hundredths % 100 }
        }

        pub fn units(&self) -> u64 {
            self.units
        }

        pub fn hundredths(&self) -> u64 {
            self.hundredths
        }

        pub fn add(&self, other: &Amount) -> Amount {
            Amount::new(self.units + other.units, self.hundredths + other.hundredths)
        }
    }
}

mod parse {
    use crate::money::Amount;

    /// `12.05` -> 12 units and 5 hundredths. `None` if the text is not `U.HH`.
    pub fn amount(text: &str) -> Option<Amount> {
        let (units, hundredths) = text.split_once('.')?;
        Some(Amount::new(units.parse::<u64>().ok()?, hundredths.parse::<u64>().ok()?))
    }
}

mod fmt {
    use crate::money::Amount;

    pub fn amount(a: &Amount) -> String {
        format!("{}.{:02}", a.units(), a.hundredths())
    }
}

fn main() {
    let root = root();
    let mut total = money::Amount::ZERO;
    while let Some(line) = root.console.read_line() {
        if let Some(a) = parse::amount(line.trim()) {
            total = total.add(&a);
        }
    }
    root.console.println(&fmt::amount(&total));
}
