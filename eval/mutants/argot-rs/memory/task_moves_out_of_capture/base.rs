// Labels each id with a tag list shared by all of them.
use argot_std::prelude::*;

fn label(id: &u32, tags: &[String]) -> String {
    format!("{}:{}", id, tags.join("+"))
}

fn main() {
    let root = root();
    let tags: Vec<String> = vec![String::from("new"), String::from("hot")];
    let ids: Vec<u32> = vec![7, 8, 9];
    let labels: Vec<String> = ids.iter().map(|id| {
        let mine = tags.clone();
        label(id, &mine)
    }).collect();
    for l in &labels {
        root.console.println(l);
    }
    root.console.println(&format!("{} tags", tags.len()));
}
