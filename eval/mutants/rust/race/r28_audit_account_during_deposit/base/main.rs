use std::thread;

struct Account {
    balance: i64,
    history: Vec<i64>,
}

impl Account {
    fn deposit(&mut self, amount: i64) {
        self.balance += amount;
        self.history.push(amount);
    }
}

fn audit(a: &Account) -> bool {
    a.history.iter().sum::<i64>() == a.balance
}

fn main() {
    let mut live = Account { balance: 0, history: Vec::new() };
    let archived = Account { balance: 70, history: vec![50, 20] };
    let ok = thread::scope(|s| {
        s.spawn(|| {
            live.deposit(50);
            live.deposit(25);
        });
        let checker = s.spawn(|| audit(&archived));
        checker.join().unwrap()
    });
    println!("audit ok: {}", ok);
    println!("live balance {} consistent {}", live.balance, audit(&live));
}
