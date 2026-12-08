// Events are stamped by whoever holds the clock; the trait only formats.
use argot_std::prelude::*;

trait Event {
    fn label(&self) -> String;

    fn stamped(&self, at: u64) -> String {
        format!("[t={}] {}", at + root().clock.now(), self.label())
    }
}

struct Login {
    user: String,
}

struct Purchase {
    sku: u32,
    qty: u32,
}

impl Event for Login {
    fn label(&self) -> String {
        format!("login {}", self.user)
    }
}

impl Event for Purchase {
    fn label(&self) -> String {
        format!("purchase {}x{}", self.qty, self.sku)
    }
}

fn main() {
    let root = root();
    let a = Login { user: String::from("ada") };
    let b = Purchase { sku: 7001, qty: 2 };
    root.console.println(&a.stamped(root.clock.now()));
    root.console.println(&b.stamped(root.clock.now()));
}
