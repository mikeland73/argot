struct Item {
    name: String,
    qty: u32,
}

fn label(item: &Item) -> String {
    let text = format!("{} x{}", item.name, item.qty);
    text
}

fn main() {
    let items = vec![
        Item { name: String::from("bolt"), qty: 40 },
        Item { name: String::from("nut"), qty: 55 },
        Item { name: String::from("washer"), qty: 12 },
    ];
    let mut total = 0;
    for it in &items {
        println!("{}", label(it));
        total += it.qty;
    }
    println!("total {}", total);
}
