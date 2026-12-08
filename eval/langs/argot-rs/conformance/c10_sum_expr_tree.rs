// c10_sum_expr_tree: prefix expressions parsed into a recursive sum type, then
// evaluated and measured by structural recursion.
use argot_std::prelude::*;

#[derive(Clone, Copy)]
enum Op {
    Add,
    Sub,
    Mul,
}

enum Expr {
    Num(i64),
    Bin(Op, Box<Expr>, Box<Expr>),
}

fn tokenize(line: &str) -> Vec<String> {
    line.replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(|t| t.to_string())
        .collect()
}

/// Parse one expression starting at `pos`; return it with the position after it.
fn parse(tokens: &[String], pos: usize) -> Option<(Expr, usize)> {
    let first = tokens.get(pos)?;
    if first == "(" {
        let op = match tokens.get(pos + 1)?.as_str() {
            "+" => Op::Add,
            "-" => Op::Sub,
            "*" => Op::Mul,
            _ => return None,
        };
        let (left, after_left) = parse(tokens, pos + 2)?;
        let (right, after_right) = parse(tokens, after_left)?;
        if tokens.get(after_right)? != ")" {
            return None;
        }
        Some((Expr::Bin(op, Box::new(left), Box::new(right)), after_right + 1))
    } else {
        Some((Expr::Num(first.parse().ok()?), pos + 1))
    }
}

fn eval(expr: &Expr) -> i64 {
    match expr {
        Expr::Num(n) => *n,
        Expr::Bin(op, left, right) => {
            let (a, b) = (eval(left), eval(right));
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
            }
        }
    }
}

fn size(expr: &Expr) -> usize {
    match expr {
        Expr::Num(_) => 1,
        Expr::Bin(_, left, right) => 1 + size(left) + size(right),
    }
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match parse(&tokenize(&line), 0) {
            Some((expr, _)) => root.console.println(&format!("{} {}", eval(&expr), size(&expr))),
            None => panic!("bad expression: {}", line),
        }
    }
}
