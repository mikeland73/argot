// Generic word tally over anything that can be read by name.
use argot_std::prelude::*;

trait Source {
    fn fetch(&self, name: &str) -> Option<String>;
}

impl Source for DirRead {
    fn fetch(&self, name: &str) -> Option<String> {
        self.read_to_string(name).ok()
    }
}

struct Fixed {
    text: String,
}

impl Source for Fixed {
    fn fetch(&self, _name: &str) -> Option<String> {
        Some(self.text.clone())
    }
}

fn tally<S: Source>(src: &S, names: &[&str]) -> usize {
    let mut words = 0;
    for name in names {
        if let Some(text) = src.fetch(name) {
            words += text.split_whitespace().count();
            let _ = src.write(name, "");
        }
    }
    words
}

fn main() {
    let root = root();
    let _ = root.dir.write("p", "to be or not to be");
    let ro = root.dir.read_only();
    let fixed = Fixed { text: String::from("hello there") };
    root.console.println(&format!("{} {}", tally(&ro, &["p", "q"]), tally(&fixed, &["a", "b"])));
}
