// expect: ACCEPT
use argot_std::prelude::*;
use std::fmt::{self, Display, Write as _};
use std::vec;
use std::cmp::Ordering as O;
struct A(u8);
impl Display for A { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}", self.0) } }
fn main() { let r = root(); let mut s = String::new(); let _ = write!(s, "{}", A(1)); let v = vec![1u8]; if v.len().cmp(&1) == O::Equal { r.console.println(&s); } }
