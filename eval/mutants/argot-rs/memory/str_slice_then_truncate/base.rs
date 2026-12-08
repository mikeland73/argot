// Splits file names into stem and extension, in place.
use argot_std::prelude::*;

fn split_ext(name: &mut String) -> String {
    match name.rfind('.') {
        Some(dot) => {
            let ext = name[dot + 1..].to_string();
            name.truncate(dot);
            ext.to_lowercase()
        }
        None => String::new(),
    }
}

fn main() {
    let root = root();
    for raw in ["report.PDF", "notes", "archive.tar.gz"].iter() {
        let mut name = raw.to_string();
        let ext = split_ext(&mut name);
        root.console.println(&format!("{} | {}", name, ext));
    }
}
