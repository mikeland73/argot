// A two-account ledger with a guarded transfer.
use argot_std::prelude::*;

struct Account {
    owner: String,
    balance: i64,
}

fn transfer(from: &mut Account, to: &mut Account, amount: i64) -> bool {
    if from.balance < amount {
        return false;
    }
    from.balance -= amount;
    to.balance += amount;
    true
}

fn show(a: &Account) -> String {
    format!("{}: {}", a.owner, a.balance)
}

fn main() {
    let root = root();
    let mut alice = Account { owner: String::from("alice"), balance: 100 };
    let mut bob = Account { owner: String::from("bob"), balance: 5 };
    let ok = transfer(&mut alice, &mut alice, 30);
    let refused = transfer(&mut bob, &mut alice, 500);
    root.console.println(&format!("{} {}", ok, refused));
    root.console.println(&show(&alice));
    root.console.println(&show(&bob));
}
