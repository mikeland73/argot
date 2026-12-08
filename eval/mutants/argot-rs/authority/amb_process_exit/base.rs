// Checks a batch of account transfers; a bad batch is reported, not fatal.
use argot_std::prelude::*;

struct Transfer {
    from: usize,
    to: usize,
    amount: u64,
}

fn apply(balances: &mut [u64], t: &Transfer) -> Result<(), String> {
    if t.from >= balances.len() || t.to >= balances.len() {
        return Err(String::from("unknown account"));
    }
    if balances[t.from] < t.amount {
        return Err(format!("insufficient funds in {}", t.from));
    }
    balances[t.from] -= t.amount;
    balances[t.to] = balances[t.to].saturating_add(t.amount);
    Ok(())
}

fn main() {
    let root = root();
    let mut balances = [100u64, 20, 0];
    let batch = [
        Transfer { from: 0, to: 1, amount: 60 },
        Transfer { from: 1, to: 2, amount: 90 },
        Transfer { from: 0, to: 2, amount: 40 },
    ];
    for t in &batch {
        if let Err(e) = apply(&mut balances, t) {
            root.console.println(&format!("skipped: {}", e));
        }
    }
    root.console.println(&format!("{:?}", balances));
}
