fn make_scaler(factor: i32) -> impl Fn(i32) -> i32 {
    let offset = factor / 2;
    move |x| x * factor + offset
}

fn apply_all(f: &dyn Fn(i32) -> i32, xs: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    for x in xs {
        out.push(f(*x));
    }
    out
}

fn main() {
    let double = make_scaler(2);
    let tenfold = make_scaler(10);
    let xs = [1, 2, 3];
    println!("{:?}", apply_all(&double, &xs));
    println!("{:?}", apply_all(&tenfold, &xs));
    println!("{}", double(tenfold(1)));
}
