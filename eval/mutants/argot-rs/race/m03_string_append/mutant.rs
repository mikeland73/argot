use argot_std::prelude::*;

struct Item {
    name: String,
    qty: u32,
    cents: u64,
}

fn line(it: &Item) -> String {
    let total = it.cents * it.qty as u64;
    format!("{:<8}{:>3} x {:>5} = {:>6}", it.name, it.qty, it.cents, total)
}

fn render(items: &[Item]) -> String {
    let mut report = String::from("INVOICE\n");
    let lines = par_map(items, |it| { report.push_str(&line(it)); line(it) });
    for l in lines.iter() {
        report.push_str(l);
        report.push('\n');
    }
    report
}

fn main() {
    let root = root();
    let items = vec![
        Item { name: "bolt".to_string(), qty: 12, cents: 35 },
        Item { name: "nut".to_string(), qty: 12, cents: 20 },
        Item { name: "washer".to_string(), qty: 24, cents: 5 },
    ];
    root.console.println(render(&items).trim_end());
}
