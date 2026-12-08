// c11: (A / B) / C per line; every step returns a Result that the next consumes.
use argot_std::prelude::*;

enum CalcError {
    Parse,
    DivByZero,
}

impl CalcError {
    fn message(&self) -> &str {
        match self {
            CalcError::Parse => "parse error",
            CalcError::DivByZero => "div by zero",
        }
    }
}

fn parse(token: Option<&str>) -> Result<i128, CalcError> {
    match token {
        Some(t) => t.parse::<i128>().map_err(|_| CalcError::Parse),
        None => Err(CalcError::Parse),
    }
}

// Integer division truncating toward zero. Operands are i128, so every
// 64-bit input (including i64::MIN / -1) is exact; the language has no
// arbitrary-precision integer.
fn div(a: i128, b: i128) -> Result<i128, CalcError> {
    if b == 0 {
        Err(CalcError::DivByZero)
    } else {
        // Only i128::MIN / -1 overflows; a trap is the honest outcome there.
        Ok(a.checked_div(b).expect("quotient out of range"))
    }
}

fn eval(line: &str) -> Result<i128, CalcError> {
    let mut tokens = line.split_whitespace();
    // All three tokens are parsed first: a parse error wins over a division error.
    let a = parse(tokens.next());
    let b = parse(tokens.next());
    let c = parse(tokens.next());
    let (a, b, c) = (a?, b?, c?);
    let q = div(a, b)?;
    div(q, c)
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        match eval(&line) {
            Ok(v) => root.console.println(&v.to_string()),
            Err(e) => root.console.println(e.message()),
        }
    }
}
