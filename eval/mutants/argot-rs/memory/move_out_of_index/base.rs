// Extracts one row of a grid, doubles it, and prints grid and row.
use argot_std::prelude::*;

fn doubled(mut row: Vec<i32>) -> Vec<i32> {
    for x in row.iter_mut() {
        *x *= 2;
    }
    row
}

fn line(xs: &[i32]) -> String {
    let parts: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
    parts.join(" ")
}

fn main() {
    let root = root();
    let grid: Vec<Vec<i32>> = vec![vec![1, 2], vec![3, 4], vec![5, 6]];
    let row = grid[1].clone();
    let twice = doubled(row);
    for r in grid.iter() {
        root.console.println(&line(r));
    }
    root.console.println(&line(&twice));
}
