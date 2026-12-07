// User Iterator impl, inline module, consts, type alias, VecDeque/BTreeSet, while-let.
// expect: ACCEPT
use argot_std::prelude::*;

const LIMIT: u64 = 50;
type Graph = BTreeMap<u64, Vec<u64>>;

mod seq {
    pub struct Fib { pub a: u64, pub b: u64 }
    impl Iterator for Fib {
        type Item = u64;
        fn next(&mut self) -> Option<u64> {
            let out = self.a;
            let next = self.a.checked_add(self.b)?;
            self.a = self.b;
            self.b = next;
            Some(out)
        }
    }
}

fn fibs_below(limit: u64) -> Vec<u64> {
    seq::Fib { a: 0, b: 1 }.take_while(|x| *x < limit).collect()
}

fn reachable(g: &Graph, start: u64) -> BTreeSet<u64> {
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);
    while let Some(n) = queue.pop_front() {
        if !seen.insert(n) { continue; }
        if let Some(next) = g.get(&n) {
            for m in next { queue.push_back(*m); }
        }
    }
    seen
}

fn classify(n: u64) -> String {
    match n {
        0 => "zero".to_string(),
        x if x % 2 == 0 => "even".to_string(),
        _ => "odd".to_string(),
    }
}

fn main() {
    let root = root();
    let mut g: Graph = BTreeMap::new();
    g.insert(1, vec![2, 3]);
    g.insert(2, vec![4]);
    g.insert(5, vec![1]);
    let r: Vec<String> = reachable(&g, 1).iter().map(|n| n.to_string()).collect();
    let (evens, odds): (Vec<u64>, Vec<u64>) = fibs_below(LIMIT).into_iter().partition(|x| x % 2 == 0);
    root.console.println(&format!("{} | {:?} {:?} | {}", r.join(","), evens, odds, classify(7)));
}
