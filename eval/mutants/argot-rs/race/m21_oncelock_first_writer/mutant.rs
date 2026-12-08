use argot_std::prelude::*;

fn width(cell: &String) -> usize {
    cell.chars().count()
}

fn pad_all(cells: &[String]) -> Vec<String> {
    let first = std::sync::OnceLock::new();
    let widths = par_map(cells, |c| *first.get_or_init(|| width(c)));
    let col = widths.iter().copied().max().unwrap_or(0);
    let mut out = Vec::new();
    for c in cells.iter() {
        out.push(format!("[{}{}]", c, " ".repeat(col - width(c))));
    }
    out
}

fn main() {
    let root = root();
    let cells: Vec<String> = ["id", "customer", "total", "due"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    root.console.println(&pad_all(&cells).join(""));
}
