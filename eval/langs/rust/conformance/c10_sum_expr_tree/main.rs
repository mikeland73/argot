use std::io::{self, BufRead};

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

/// Recursive-descent parser over the tokens of one line.
struct Parser<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn next(&mut self) -> &'a str {
        let tok = self.tokens[self.pos];
        self.pos += 1;
        tok
    }

    fn expr(&mut self) -> Expr {
        let tok = self.next();
        if tok != "(" {
            return Expr::Num(tok.parse().expect("integer"));
        }
        let op = match self.next() {
            "+" => Op::Add,
            "-" => Op::Sub,
            "*" => Op::Mul,
            other => panic!("unknown operator {other}"),
        };
        let left = self.expr();
        let right = self.expr();
        assert_eq!(self.next(), ")", "expected closing parenthesis");
        Expr::Bin(op, Box::new(left), Box::new(right))
    }
}

fn parse(line: &str) -> Expr {
    let spaced = line.replace('(', " ( ").replace(')', " ) ");
    let mut parser = Parser { tokens: spaced.split_whitespace().collect(), pos: 0 };
    parser.expr()
}

fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Bin(op, a, b) => {
            let (a, b) = (eval(a), eval(b));
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
            }
        }
    }
}

fn size(e: &Expr) -> usize {
    match e {
        Expr::Num(_) => 1,
        Expr::Bin(_, a, b) => 1 + size(a) + size(b),
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        let tree = parse(&line);
        println!("{} {}", eval(&tree), size(&tree));
    }
}
