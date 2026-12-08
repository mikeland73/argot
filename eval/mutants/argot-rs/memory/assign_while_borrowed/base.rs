// Reloads a profile and logs the one that was replaced.
use argot_std::prelude::*;

struct Profile {
    name: String,
    level: u8,
}

fn load(level: u8) -> Profile {
    let name = if level > 1 { String::from("admin") } else { String::from("guest") };
    Profile { name: name, level: level }
}

fn main() {
    let root = root();
    let mut current = load(1);
    let active = current.name.clone();
    current = load(2);
    root.console.println(&format!("replaced {}", active));
    root.console.println(&format!("now {} (level {})", current.name, current.level));
}
