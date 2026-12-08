use std::thread;

fn row_sum(row: &Vec<i32>) -> i32 {
    row.iter().sum()
}

fn main() {
    let mut grid = vec![vec![1, 2], vec![3, 4], vec![5, 6]];
    let mut rest_sum = 0;
    let (head, tail) = grid.split_first_mut().unwrap();
    thread::scope(|s| {
        s.spawn(|| {
            head[0] = 100;
            head[1] = 200;
        });
        s.spawn(|| {
            rest_sum = tail.iter().map(row_sum).sum();
        });
    });
    println!("rest sum {}", rest_sum);
    println!("grid {:?}", grid);
}
