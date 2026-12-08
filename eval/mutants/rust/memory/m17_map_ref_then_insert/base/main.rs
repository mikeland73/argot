use std::collections::HashMap;

fn restock(stock: &mut HashMap<&'static str, u32>, item: &'static str, n: u32) {
    *stock.entry(item).or_insert(0) += n;
}

fn main() {
    let mut stock: HashMap<&'static str, u32> = HashMap::new();
    restock(&mut stock, "apple", 12);
    restock(&mut stock, "plum", 4);
    let apples = *stock.get("apple").unwrap();
    stock.insert("pear", apples + 3);
    restock(&mut stock, "plum", 1);
    println!("apples {}", apples);
    let mut names: Vec<&&str> = stock.keys().collect();
    names.sort();
    for n in names {
        println!("{} = {}", n, stock[*n]);
    }
}
