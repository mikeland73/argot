// Moves the weight of one cell of a row onto another cell.
use argot_std::prelude::*;

fn shift(from: &mut u32, to: &mut u32) {
    *to += *from;
    *from = 0;
}

fn main() {
    let root = root();
    let mut row: [u32; 4] = [5, 0, 9, 1];
    let mut carry: u32 = 0;
    shift(&mut row[2], &mut carry);
    row[0] += carry;
    let (head, tail) = row.split_at_mut(1);
    shift(&mut tail[2], &mut head[0]);
    let shown: Vec<String> = row.iter().map(|x| x.to_string()).collect();
    root.console.println(&shown.join(" "));
}
