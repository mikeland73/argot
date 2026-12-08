use argot_std::prelude::*;

fn weight(v: &u32) -> u64 {
    (*v as u64) * (*v as u64)
}

fn row_sums(grid: &[Vec<u32>]) -> (Vec<u64>, u64) {
    let mut grand = 0u64;
    let sums = par_map(grid, |row| {
        let cells = par_map(row, |v| { grand += weight(v); weight(v) });
        cells.iter().sum::<u64>()
    });
    for s in sums.iter() {
        grand += *s;
    }
    (sums, grand)
}

fn main() {
    let root = root();
    let grid = vec![vec![1, 2, 3], vec![4, 5, 6], vec![7, 8, 9]];
    let (sums, grand) = row_sums(&grid);
    root.console.println(&format!("{:?} total {}", sums, grand));
}
