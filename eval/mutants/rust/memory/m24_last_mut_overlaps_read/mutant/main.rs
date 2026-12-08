fn carry_forward(totals: &mut Vec<i64>) {
    let opening = totals[0];
    let last = totals.last_mut().unwrap();
    *last += totals[0];
}

fn main() {
    let mut year = vec![120i64, -30, 45, 10];
    carry_forward(&mut year);
    println!("year {:?}", year);
    let mut single = vec![8i64];
    carry_forward(&mut single);
    println!("single {:?}", single);
    let net: i64 = year.iter().sum();
    println!("net {}", net);
    if net > 0 {
        println!("in the black");
    } else {
        println!("in the red");
    }
}
