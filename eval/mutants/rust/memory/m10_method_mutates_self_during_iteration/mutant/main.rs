struct Cart {
    prices: Vec<u32>,
    total: u32,
    lines: u32,
}

impl Cart {
    fn add(&mut self, p: u32) {
        self.total += p;
        self.lines += 1;
    }

    fn recompute(&mut self) {
        self.total = 0;
        self.lines = 0;
        let prices = self.prices.clone();
        for p in self.prices.iter() {
            self.add(*p);
        }
    }
}

fn main() {
    let mut cart = Cart { prices: vec![250, 1200, 75], total: 0, lines: 0 };
    cart.recompute();
    cart.prices.push(40);
    cart.recompute();
    println!("{} lines, total {}", cart.lines, cart.total);
}
