// A tiny calculator: one command line is read from the console capability.
use argot_std::prelude::*;

fn eval(args: &[String]) -> Result<i64, String> {
    if args.len() != 3 {
        return Err(format!("expected 3 words, got {}", args.len()));
    }
    let a: i64 = args[0].parse().map_err(|_| String::from("bad left operand"))?;
    let b: i64 = args[2].parse().map_err(|_| String::from("bad right operand"))?;
    match args[1].as_str() {
        "+" => a.checked_add(b).ok_or(String::from("overflow")),
        "-" => a.checked_sub(b).ok_or(String::from("overflow")),
        "*" => a.checked_mul(b).ok_or(String::from("overflow")),
        "/" => a.checked_div(b).ok_or(String::from("division by zero")),
        op => Err(format!("unknown operator {}", op)),
    }
}

fn main() {
    let root = root();
    let line = root.console.read_line().unwrap_or_default();
    let args: Vec<String> = line.split_whitespace().map(|w| w.to_string()).collect();
    match eval(&args) {
        Ok(v) => root.console.println(&format!("{}", v)),
        Err(e) => root.console.println(&format!("error: {}", e)),
    }
}
