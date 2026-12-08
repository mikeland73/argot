fn add_row(dst: &mut [i32], src: &[i32]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += *s;
    }
}

fn show(m: &Vec<Vec<i32>>) {
    for row in m {
        let cells: Vec<String> = row.iter().map(|c| c.to_string()).collect();
        println!("{}", cells.join(" "));
    }
}

fn main() {
    let mut m = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let second = m[1].clone();
    add_row(&mut m[0], &second);
    let first = m[0].clone();
    add_row(&mut m[0], &first);
    show(&m);
    println!("corner {}", m[0][0]);
}
