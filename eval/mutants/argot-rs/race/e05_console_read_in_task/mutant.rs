use argot_std::prelude::*;

fn apply(op: &String, arg: &String) -> i64 {
    let v = arg.trim().parse::<i64>().unwrap_or(0);
    match op.as_str() {
        "double" => v * 2,
        "negate" => -v,
        "square" => v * v,
        _ => v,
    }
}

fn run_ops(console: &Console, ops: &[String]) -> Vec<i64> {
    let mut jobs = Vec::new();
    for op in ops.iter() {
        jobs.push((op.clone(), console.read_line().unwrap_or_default()));
    }
    par_map(&jobs, |j| apply(&j.0, &console.read_line().unwrap_or_default()))
}

fn main() {
    let root = root();
    let ops: Vec<String> = ["double", "negate", "square"].iter().map(|s| s.to_string()).collect();
    let out = run_ops(&root.console, &ops);
    root.console.println(&format!("{:?}", out));
}
