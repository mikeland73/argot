// E2: parallel word count (docs/designs/familiar-host.md, section 5).
use argot_std::prelude::*;

fn word_counts(text: &str) -> BTreeMap<String, u64> {
    // The design's listing writes `let mut m = BTreeMap::new();`; rustc cannot infer
    // the value type before `saturating_add` is called, so the annotation is needed.
    let mut m: BTreeMap<String, u64> = BTreeMap::new();
    for w in text.split_whitespace() {
        let c = m.entry(w.to_string()).or_insert(0);
        *c = c.saturating_add(1);
    }
    m
}

fn merge(mut a: BTreeMap<String, u64>, b: BTreeMap<String, u64>) -> BTreeMap<String, u64> {
    for (k, n) in b {
        let c = a.entry(k).or_insert(0);
        *c = c.saturating_add(n);
    }
    a
}

fn count_words(dir: &DirRead, names: &[String]) -> Result<BTreeMap<String, u64>, IoError> {
    let parts = par_map(names, |name| dir.read_to_string(name).map(|t| word_counts(&t)));
    let mut total = BTreeMap::new();
    for p in parts {
        total = merge(total, p?);
    }
    Ok(total)
}

fn main() {
    let root = root();
    // An in-memory directory: the example leaves no files behind. `root.dir`
    // (the working directory) has the same type and the same effects.
    let dir = root.mem_dir();
    let files = [("a.txt", "the cat sat"), ("b.txt", "the dog sat"), ("c.txt", "the end")];
    for (name, text) in files {
        if dir.write(name, text).is_err() {
            root.console.println("write failed");
            return;
        }
    }
    let ro = dir.read_only();
    let names = ro.list();
    match count_words(&ro, &names) {
        Ok(total) => {
            for (word, n) in &total {
                root.console.println(&format!("{} {}", word, n));
            }
        }
        Err(e) => root.console.println(&format!("error: {}", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_across_files_deterministically() {
        let root = root();
        let dir = root.mem_dir();
        dir.write("a.txt", "the cat sat").unwrap();
        dir.write("b.txt", "the dog sat").unwrap();
        let ro = dir.read_only();
        let names = ro.list();
        let total = count_words(&ro, &names).unwrap();
        let got: Vec<(String, u64)> = total.into_iter().collect();
        let want: Vec<(String, u64)> =
            [("cat", 1), ("dog", 1), ("sat", 2), ("the", 2)].iter().map(|(w, n)| (w.to_string(), *n)).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn missing_file_is_an_error() {
        let root = root();
        let ro = root.mem_dir().read_only();
        assert_eq!(count_words(&ro, &["nope".to_string()]), Err(IoError::NotFound("nope".to_string())));
    }
}
