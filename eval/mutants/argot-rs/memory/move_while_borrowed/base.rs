// Archives a configuration and logs which one it was.
use argot_std::prelude::*;

struct Config {
    name: String,
    retries: u8,
}

fn archive(cfg: Config) -> Vec<String> {
    let mut out = Vec::new();
    out.push(cfg.name);
    out.push(cfg.retries.to_string());
    out
}

fn main() {
    let root = root();
    let cfg = Config { name: String::from("staging"), retries: 3 };
    let label = &cfg.name;
    root.console.println(&format!("archiving {}", label));
    let stored = archive(cfg);
    root.console.println(&stored.join("/"));
}
