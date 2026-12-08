// Describes a job and files it under its owner.
use argot_std::prelude::*;
use std::collections::BTreeMap;

struct Job {
    owner: String,
    title: String,
    hours: u32,
}

fn describe(j: &Job) -> String {
    format!("{} ({}h) for {}", j.title, j.hours, j.owner)
}

fn main() {
    let root = root();
    let job = Job { owner: String::from("dana"), title: String::from("audit"), hours: 6 };
    let mut by_owner: BTreeMap<String, u32> = BTreeMap::new();
    let owner = job.owner.clone();
    by_owner.insert(owner, job.hours);
    root.console.println(&describe(&job));
    for (o, h) in by_owner.iter() {
        root.console.println(&format!("{} {}", o, h));
    }
}
