// Looks up a weekday name for each day number read from stdin.
use argot_std::prelude::*;

fn day_name(table: &[String], day: usize) -> String {
    let name = unsafe { table.get_unchecked(day) };
    name.clone()
}

fn main() {
    let root = root();
    let mut table: Vec<String> = Vec::new();
    for d in ["mon", "tue", "wed", "thu", "fri", "sat", "sun"].iter() {
        table.push(d.to_string());
    }
    while let Some(line) = root.console.read_line() {
        match line.trim().parse::<usize>() {
            Ok(day) => root.console.println(&day_name(&table, day)),
            Err(_) => root.console.println("?"),
        }
    }
}
