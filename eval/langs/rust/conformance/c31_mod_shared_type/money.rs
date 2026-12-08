//! The shared amount type: whole units and hundredths.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Money {
    units: u64,
    hundredths: u8, // invariant: < 100
}

impl Money {
    pub const ZERO: Money = Money { units: 0, hundredths: 0 };

    /// `hundredths` must be below 100.
    pub fn new(units: u64, hundredths: u8) -> Option<Money> {
        (hundredths < 100).then_some(Money { units, hundredths })
    }

    pub fn units(self) -> u64 {
        self.units
    }

    pub fn hundredths(self) -> u8 {
        self.hundredths
    }

    pub fn add(self, other: Money) -> Money {
        let h = self.hundredths + other.hundredths;
        Money {
            units: self.units + other.units + u64::from(h / 100),
            hundredths: h % 100,
        }
    }
}
