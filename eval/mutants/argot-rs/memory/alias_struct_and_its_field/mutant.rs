// Charges a ledger's own fee against each of its balances.
use argot_std::prelude::*;

struct Ledger {
    fee: i64,
    balances: Vec<i64>,
}

fn apply_fee(ledger: &mut Ledger, fee: &i64) {
    ledger.fee = 0;
    for b in ledger.balances.iter_mut() {
        *b -= *fee;
    }
}

fn main() {
    let root = root();
    let mut ledger = Ledger { fee: 3, balances: vec![50, 20, 9] };
    let fee = ledger.fee;
    apply_fee(&mut ledger, &ledger.fee);
    for b in ledger.balances.iter() {
        root.console.println(&b.to_string());
    }
    root.console.println(&format!("fee now {}", ledger.fee));
}
