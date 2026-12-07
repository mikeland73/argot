// An invariant-carrying type used only through its own methods.
// expect: ACCEPT
use argot_std::prelude::*;

#[invariant(self.items.len() <= self.cap)]
#[derive(Clone, Debug)]
struct Bounded { items: Vec<u64>, cap: usize }

impl Bounded {
    #[ensures(result.items.len() == 0)]
    fn new(cap: usize) -> Bounded { Bounded { items: Vec::new(), cap } }

    #[ensures(result == (old(self.items.len()) < self.cap))]
    fn push(&mut self, v: u64) -> bool {
        if self.items.len() >= self.cap { return false; }
        self.items.push(v);
        true
    }

    fn items(&self) -> &[u64] { &self.items }
    fn len(&self) -> usize { self.items.len() }
}

fn fill(b: &mut Bounded, xs: &[u64]) -> usize {
    let mut n = 0usize;
    for x in xs { if b.push(*x) { n = n.saturating_add(1); } }
    n
}

fn main() {
    let root = root();
    let mut b = Bounded::new(2);
    let n = fill(&mut b, &[1, 2, 3]);
    let copy = b.clone();
    root.console.println(&format!("{} {} {:?} {:?}", n, b.len(), b.items(), copy));
}
