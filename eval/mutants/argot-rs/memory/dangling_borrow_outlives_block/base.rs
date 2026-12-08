// Finds the longest cleaned-up field of a record.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let raw = vec!["  pear ", "apricot  ", " fig", "banana"];
    let cleaned: Vec<String> = raw.iter().map(|s| s.trim().to_string()).collect();
    let mut longest: &str = "";
    {
        for s in cleaned.iter() {
            if s.len() > longest.len() {
                longest = s;
            }
        }
    }
    root.console.println(longest);
    root.console.println(&longest.len().to_string());
}
