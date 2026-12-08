// An inventory that queues a reorder line for every empty item.
use argot_std::prelude::*;

struct Item {
    name: String,
    qty: u32,
}

struct Inventory {
    items: Vec<Item>,
}

impl Inventory {
    fn reorder(&mut self, name: &str) {
        let line = Item { name: format!("reorder:{}", name), qty: 10 };
        self.items.push(line);
    }

    fn restock(&mut self) {
        let n = self.items.len();
        for i in 0..n {
            let name = self.items[i].name.clone();
            if self.items[i].qty == 0 {
                self.reorder(&name);
            }
        }
    }
}

fn main() {
    let root = root();
    let mut inv = Inventory { items: Vec::new() };
    inv.items.push(Item { name: String::from("tape"), qty: 0 });
    inv.items.push(Item { name: String::from("glue"), qty: 4 });
    inv.restock();
    for it in inv.items.iter() {
        root.console.println(&format!("{} {}", it.name, it.qty));
    }
}
