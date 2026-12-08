use std::collections::BTreeMap;

trait Absorb {
    fn absorb(&mut self, other: &Self);
}

struct Stock {
    items: BTreeMap<&'static str, u32>,
}

impl Absorb for Stock {
    fn absorb(&mut self, other: &Self) {
        for (name, qty) in &other.items {
            *self.items.entry(*name).or_insert(0) += *qty;
            self.items.entry("total").and_modify(|t| *t += *qty).or_insert(*qty);
        }
    }
}

fn restock<T: Absorb>(shelf: &mut T, delivery: &T) {
    shelf.absorb(delivery);
}

fn main() {
    let mut shelf = Stock { items: BTreeMap::from([("bolt", 40), ("nut", 25)]) };
    let delivery = Stock { items: BTreeMap::from([("nut", 5), ("washer", 60)]) };
    restock(&mut shelf, &delivery);
    restock(&mut shelf, &delivery);
    for (name, qty) in &shelf.items {
        println!("{} {}", name, qty);
    }
}
