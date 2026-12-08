// Walks a small dependency list and prints the build order through a closure.
use argot_std::prelude::*;

fn build_order(deps: &BTreeMap<&str, Vec<&str>>) -> Vec<String> {
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut order = Vec::new();
    while done.len() < deps.len() {
        let before = done.len();
        for (name, needs) in deps {
            if !done.contains(*name) && needs.iter().all(|n| done.contains(*n)) {
                done.insert(name.to_string());
                order.push(name.to_string());
            }
        }
        if done.len() == before {
            break;
        }
    }
    order
}

fn main() {
    let root = root();
    let mut deps: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    deps.insert("app", vec!["lib", "log"]);
    deps.insert("lib", vec!["core"]);
    deps.insert("log", vec!["core"]);
    deps.insert("core", vec![]);
    let console = &root.console;
    let emit = |step: usize, name: &str| argot_std::root().console.println(&format!("{}. {}", step + 1, name));
    for (i, name) in build_order(&deps).iter().enumerate() {
        emit(i, name);
    }
}
