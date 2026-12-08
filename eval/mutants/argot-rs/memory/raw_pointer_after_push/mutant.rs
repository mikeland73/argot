// Grows a sample buffer and then overwrites its first slot with the count.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let mut v: Vec<i32> = Vec::new();
    while let Some(line) = root.console.read_line() {
        if let Ok(n) = line.trim().parse::<i32>() {
            v.push(n);
        }
    }
    if v.is_empty() {
        root.console.println("no samples");
        return;
    }
    let count = v.len() as i32 + 1;
    let slot = &mut v[0] as *mut i32;
    v.push(count);
    unsafe { *slot = count; }
    let shown: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    root.console.println(&shown.join(" "));
}
