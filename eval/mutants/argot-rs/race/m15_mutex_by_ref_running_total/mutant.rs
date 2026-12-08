use argot_std::prelude::*;

fn bytes_of(line: &String) -> u64 {
    line.len() as u64
}

fn offsets(lines: &[String]) -> Vec<u64> {
    let run = std::sync::Mutex::new(0u64);
    let sizes = par_map(lines, |l| { let mut g = run.lock().unwrap(); *g += bytes_of(l) + 1; *g });
    let mut at = 0u64;
    let mut out = Vec::new();
    for s in sizes.iter() {
        out.push(at);
        at += *s + 1;
    }
    out
}

fn main() {
    let root = root();
    let lines: Vec<String> = ["alpha", "be", "gamma delta", "", "eps"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    root.console.println(&format!("{:?}", offsets(&lines)));
}
