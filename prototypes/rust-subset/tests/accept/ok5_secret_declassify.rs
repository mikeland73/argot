// Legitimate secret handling: map with a named trap-free function, and a
// policy-scoped declassification whose token comes from main.
// expect: ACCEPT
// expect-effects: check_password = {declassify(Auth)}
use argot_std::prelude::*;

struct Auth;
struct User { name: String, pw_hash: Secret<String, Auth> }

fn hash_len(h: &String) -> usize { h.len() }

fn fold_hash(h: &String) -> u64 {
    let mut acc: u64 = 1469598103934665603;
    for b in h.bytes() { acc = (acc ^ u64::from(b)).wrapping_mul(1099511628211); }
    acc
}

fn strength(u: &User) -> Secret<usize, Auth> { u.pw_hash.map(hash_len) }

fn check_password(u: &User, candidate: &str, d: &Declass<Auth>) -> bool {
    let digest = u.pw_hash.map(fold_hash).declassify(d);
    digest == fold_hash(&candidate.to_string())
}

fn main() {
    let root = root();
    let d = root.declass::<Auth>();
    let u = User { name: "ada".to_string(), pw_hash: Secret::new("hunter2".to_string()) };
    let _ = strength(&u);
    root.console.println(&format!("{} {}", u.name, check_password(&u, "hunter2", &d)));
}
