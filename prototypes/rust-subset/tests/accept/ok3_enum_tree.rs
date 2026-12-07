// Enums, Box recursion, match, Result with `?`.
// expect: ACCEPT
use argot_std::prelude::*;

#[derive(Clone, Debug, PartialEq)]
enum Expr { Num(i64), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>), Div(Box<Expr>, Box<Expr>) }

#[derive(Debug, PartialEq)]
enum EvalError { Overflow, DivideByZero }

fn eval(e: &Expr) -> Result<i64, EvalError> {
    match e {
        Expr::Num(n) => Ok(*n),
        Expr::Add(a, b) => eval(a)?.checked_add(eval(b)?).ok_or(EvalError::Overflow),
        Expr::Mul(a, b) => eval(a)?.checked_mul(eval(b)?).ok_or(EvalError::Overflow),
        Expr::Div(a, b) => {
            let d = eval(b)?;
            if d == 0 { return Err(EvalError::DivideByZero); }
            eval(a)?.checked_div(d).ok_or(EvalError::Overflow)
        }
    }
}

fn main() {
    let root = root();
    let e = Expr::Add(Box::new(Expr::Num(2)), Box::new(Expr::Mul(Box::new(Expr::Num(3)), Box::new(Expr::Num(4)))));
    let bad = Expr::Div(Box::new(Expr::Num(1)), Box::new(Expr::Num(0)));
    root.console.println(&format!("{:?} {:?}", eval(&e), eval(&bad)));
}
