struct Account {
    id: u32,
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

fn main() {
    let mut checking = Account { id: 1, balance: 500 };
    let mut savings = Account { id: 2, balance: 100 };
    let ok = transfer(&mut checking, &mut savings, 200);
    println!("transfer ok: {}", ok);
    let refused = transfer(&mut savings, &mut checking, 1000);
    println!("overdraft ok: {}", refused);
    for a in [&checking, &savings] {
        println!("account {} balance {}", a.id, a.balance);
    }
}
