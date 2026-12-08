// c09_sum_optional: lookup returns Option; the caller handles both cases.
use argot_std::prelude::*;
use std::collections::BTreeMap;

struct Settings {
    entries: BTreeMap<String, String>,
}

impl Settings {
    /// Parse `key=value` pairs separated by spaces; the value may be empty.
    fn parse(line: &str) -> Settings {
        let mut entries = BTreeMap::new();
        for pair in line.split_whitespace() {
            match pair.split_once('=') {
                Some((key, value)) => {
                    entries.insert(key.to_string(), value.to_string());
                }
                None => panic!("expected key=value: {}", pair),
            }
        }
        Settings { entries }
    }

    /// The value for `key`, or `None` if the key is absent.
    fn lookup(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(|value| value.as_str())
    }
}

fn main() {
    let root = root();
    let settings = Settings::parse(&root.console.read_line().unwrap_or_default());
    while let Some(key) = root.console.read_line() {
        if key.is_empty() {
            continue;
        }
        match settings.lookup(&key) {
            Some(value) => root.console.println(value),
            None => root.console.println("none"),
        }
    }
}
