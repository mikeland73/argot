// expect: ACCEPT
use argot_std::prelude::*;
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct P { k: u64, name: String }
const KB: usize = 4 * 1024;
#[no_trap]
fn f(v: &mut Vec<P>, w: &mut Vec<u64>, m: &mut BTreeMap<P, u64>) -> String {
    v.sort();
    w.sort_unstable();
    let n = const { 2 + 3 };
    if let Some(p) = v.first() { m.insert(p.clone(), 1); }
    format!("{} {:?} {} {} {}", w.len(), v.first(), m.len(), KB, n)
}
struct Tree { kids: Vec<Tree>, v: u64 }
impl std::fmt::Display for Tree {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.v)?;
        for k in &self.kids { write!(f, " {}", k)?; }
        Ok(())
    }
}
struct Auth;
fn dup(s: &String) -> String { s.clone() }
fn copy2(s: &Secret<String, Auth>, n: &Secret<u64, Auth>) -> (Secret<String, Auth>, Secret<u64, Auth>) { (s.map(dup), n.clone()) }
fn main() {
    let root = root();
    let mut v = vec![P { k: 2, name: "b".to_string() }, P { k: 1, name: "a".to_string() }];
    let mut w = vec![3u64, 1, 2];
    let mut m = BTreeMap::new();
    root.console.println(&f(&mut v, &mut w, &mut m));
    let t = Tree { kids: vec![Tree { kids: Vec::new(), v: 2 }], v: 1 };
    root.console.println(&format!("{} {}", t, u64::MAX));
    let _ = copy2(&Secret::new("x".to_string()), &Secret::new(1));
}
