// c32: two modules export a function of the same name; main calls both by qualified name.
use argot_std::prelude::*;

mod metric {
    pub fn describe(mm: u64) -> String {
        format!("{} cm {} mm", mm / 10, mm % 10)
    }
}

mod imperial {
    const MM_PER_INCH: u64 = 25;

    pub fn describe(mm: u64) -> String {
        format!("{} in", mm / MM_PER_INCH)
    }
}

fn main() {
    let root = root();
    while let Some(line) = root.console.read_line() {
        if let Ok(mm) = line.trim().parse::<u64>() {
            root.console.println(&format!("{} / {}", metric::describe(mm), imperial::describe(mm)));
        }
    }
}
