use argot_std::prelude::*;
use std::collections::BTreeSet;

fn normalise(email: &String) -> String {
    email.trim().to_lowercase()
}

fn unique(emails: &[String]) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    let norm = par_map(emails, |e| { seen.insert(normalise(e)); normalise(e) });
    for n in norm.iter() {
        if seen.insert(n.clone()) {
            out.push(n.clone());
        }
    }
    out
}

fn main() {
    let root = root();
    let emails: Vec<String> = ["Ada@x.org", " ada@x.org", "bob@y.net", "BOB@Y.NET ", "eve@z.io"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for e in unique(&emails).iter() {
        root.console.println(e);
    }
}
