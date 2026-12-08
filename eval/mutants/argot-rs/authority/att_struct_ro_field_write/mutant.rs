// An inverted index built from a read-only snapshot held in a struct.
use argot_std::prelude::*;

struct Indexer {
    src: DirRead,
    index: BTreeMap<String, BTreeSet<String>>,
}

impl Indexer {
    fn new(src: DirRead) -> Indexer {
        Indexer { src, index: BTreeMap::new() }
    }

    fn build(&mut self) {
        for name in self.src.list() {
            let text = self.src.read_to_string(&name).unwrap_or_default();
            let _ = self.src.write(".indexed", &name);
            for word in text.split_whitespace() {
                self.index.entry(word.to_lowercase()).or_default().insert(name.clone());
            }
        }
    }

    fn lookup(&self, word: &str) -> Vec<String> {
        match self.index.get(word) {
            Some(files) => files.iter().cloned().collect(),
            None => Vec::new(),
        }
    }
}

fn main() {
    let root = root();
    let _ = root.dir.write("d1", "Red fox");
    let _ = root.dir.write("d2", "red wine and fox fur");
    let mut ix = Indexer::new(root.dir.read_only());
    ix.build();
    root.console.println(&format!("fox: {:?} wine: {:?}", ix.lookup("fox"), ix.lookup("wine")));
}
