// Applies a discount to prices looked up in a frozen table.
use argot_std::prelude::*;

fn discounted(prices: TableRead<u32, u32>, ids: &[u32], percent: u32) -> Vec<Option<u32>> {
    let mut table = Table { rows: prices.rows, _not_sync: std::marker::PhantomData };
    table.remove(&1);
    let mut out = Vec::new();
    for id in ids {
        let p = table.get(id).map(|p| p - p * percent / 100);
        out.push(p);
    }
    out
}

fn main() {
    let root = root();
    let mut t: Table<u32, u32> = root.table();
    t.insert(1, 2000);
    t.insert(2, 450);
    t.insert(5, 80);
    let frozen = t.into_read();
    let res = discounted(frozen, &[1, 2, 3, 5], 25);
    root.console.println(&format!("{:?}", res));
}
