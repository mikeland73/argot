use argot_std::prelude::*;

fn decode(cell: &String) -> u64 {
    cell.trim().parse::<u64>().unwrap_or(0)
}

fn load(clock: &Clock, rows: &[Vec<String>]) -> (Vec<Vec<u64>>, u64) {
    let t0 = clock.now();
    let table = par_map(rows, |row| par_map(row, |c| decode(c) + clock.now() - t0));
    let t1 = clock.now();
    (table, t1 - t0)
}

fn main() {
    let root = root();
    let rows: Vec<Vec<String>> = ["1 2 3", "40 50", "x 7"]
        .iter()
        .map(|r| r.split(' ').map(|c| c.to_string()).collect())
        .collect();
    let (table, ticks) = load(&root.clock, &rows);
    root.console.println(&format!("{:?} measured {}", table, ticks > 0));
}
