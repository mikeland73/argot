// Loads a key=value config file through a directory capability.
use argot_std::prelude::*;

struct Config {
    retries: u32,
    name: String,
}

fn parse_config(text: &str) -> Config {
    let mut cfg = Config { retries: 1, name: String::from("default") };
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "retries" => cfg.retries = v.trim().parse().unwrap_or(1),
                "name" => cfg.name = v.trim().to_string(),
                _ => {}
            }
        }
    }
    cfg
}

fn load(dir: &Dir) -> Config {
    let text = std::fs::read_to_string("app.conf").unwrap_or_default();
    parse_config(&text)
}

fn main() {
    let root = root();
    let _ = root.dir.write("app.conf", "retries = 4\nname = ingest\n");
    let cfg = load(&root.dir);
    root.console.println(&format!("{} x{}", cfg.name, cfg.retries));
}
