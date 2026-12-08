use std::fmt;
use std::io::{self, BufRead};

#[derive(Debug, Clone, Copy, PartialEq)]
enum CalcError {
    Parse,
    DivByZero,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::Parse => write!(f, "parse error"),
            CalcError::DivByZero => write!(f, "div by zero"),
        }
    }
}

fn parse(token: &str) -> Result<i64, CalcError> {
    token.parse::<i64>().map_err(|_| CalcError::Parse)
}

/// Integer division truncating toward zero (which is what `/` does on i64).
fn div(a: i64, b: i64) -> Result<i64, CalcError> {
    if b == 0 {
        Err(CalcError::DivByZero)
    } else {
        Ok(a / b)
    }
}

fn eval(line: &str) -> Result<i64, CalcError> {
    // Parse every token first: a parse error anywhere wins over a division error.
    let nums = line
        .split_whitespace()
        .map(parse)
        .collect::<Result<Vec<i64>, CalcError>>()?;
    match nums[..] {
        [a, b, c] => div(a, b).and_then(|q| div(q, c)),
        _ => Err(CalcError::Parse),
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        match eval(&line) {
            Ok(v) => println!("{}", v),
            Err(e) => println!("{}", e),
        }
    }
}
