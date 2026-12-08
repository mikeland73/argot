fn append_doubled(dst: &mut Vec<i32>, src: &Vec<i32>) {
    for x in src {
        dst.push(*x * 2);
    }
}

fn main() {
    let mut a = vec![1, 2, 3];
    let b = vec![10, 20];
    append_doubled(&mut a, &b);
    println!("after b: {:?}", a);
    let snapshot = a.clone();
    append_doubled(&mut a, &snapshot);
    println!("after self: {:?}", a);
    let sum: i32 = a.iter().sum();
    println!("sum {}", sum);
    println!("len {}", a.len());
    println!("b untouched: {:?}", b);
    println!("largest {}", a.iter().max().unwrap());
}
