use argot_std::prelude::*;

struct Ledger {
    total: u64,
    entries: u32,
}

impl Ledger {
    fn post(&mut self, cents: u64) {
        self.total += cents;
        self.entries += 1;
    }
}

fn fee(amount: &u64) -> u64 {
    (*amount * 29) / 1000 + 30
}

fn settle(amounts: &[u64]) -> Ledger {
    let mut ledger = Ledger { total: 0, entries: 0 };
    let fees = par_map(amounts, |a| { ledger.post(fee(a)); fee(a) });
    for f in fees.iter() {
        ledger.post(*f);
    }
    ledger
}

fn main() {
    let root = root();
    let ledger = settle(&[1000, 2500, 990, 12000]);
    root.console.println(&format!("{} fees, {} cents", ledger.entries, ledger.total));
}
