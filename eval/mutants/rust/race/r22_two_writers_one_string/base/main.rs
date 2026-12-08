use std::thread;

fn render(out: &mut String, rows: &[u32]) {
    for r in rows {
        out.push_str(&format!("[{}]", r));
    }
}

fn main() {
    let rows = [7u32, 14, 21, 28, 35];
    let mut out = String::new();
    thread::scope(|s| {
        let head = s.spawn(|| {
            let mut part = String::new();
            render(&mut part, &rows[..2]);
            part
        });
        render(&mut out, &rows[2..]);
        let first = head.join().unwrap();
        out.insert_str(0, &first);
    });
    println!("{}", out);
    println!("{} chars", out.len());
}
