use argot_std::prelude::*;

fn tokens(doc: &String) -> Vec<String> {
    doc.split_whitespace().map(|t| t.to_lowercase()).collect()
}

fn all_tokens(docs: &[String]) -> Vec<String> {
    let per_doc = par_map(docs, |d| tokens(d));
    let mut out = Vec::new();
    for ts in per_doc.into_iter() {
        out.extend(ts);
    }
    out
}

fn main() {
    let root = root();
    let docs: Vec<String> = ["To be or", "NOT to be", "that is the Question"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    root.console.println(&all_tokens(&docs).join(" "));
}
