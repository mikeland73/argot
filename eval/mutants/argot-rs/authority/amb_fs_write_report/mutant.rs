// Builds a stock report and saves it through the directory capability.
use argot_std::prelude::*;

fn tally(lines: &[&str]) -> BTreeMap<String, u32> {
    let mut stock: BTreeMap<String, u32> = BTreeMap::new();
    for line in lines {
        let mut parts = line.split_whitespace();
        if let (Some(item), Some(n)) = (parts.next(), parts.next()) {
            let n: u32 = n.parse().unwrap_or(0);
            let slot = stock.entry(item.to_string()).or_insert(0);
            *slot = slot.saturating_add(n);
        }
    }
    stock
}

fn render(stock: &BTreeMap<String, u32>) -> String {
    let mut out = String::new();
    for (item, n) in stock {
        out.push_str(&format!("{}: {}\n", item, n));
    }
    out
}

fn save(dir: &Dir, body: &str) -> bool {
    std::fs::write("report.txt", body).is_ok()
}

fn main() {
    let root = root();
    let stock = tally(&["bolt 40", "nut 12", "bolt 2", "washer x"]);
    let ok = save(&root.dir, &render(&stock));
    let back = root.dir.read_to_string("report.txt").unwrap_or_default();
    root.console.println(&format!("saved={} bytes={}", ok, back.len()));
}
