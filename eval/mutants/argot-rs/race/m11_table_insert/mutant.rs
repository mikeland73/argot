use argot_std::prelude::*;

fn parse_row(line: &String) -> (u64, String) {
    let mut parts = line.splitn(2, ':');
    let id = parts.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
    let name = parts.next().unwrap_or("").to_string();
    (id, name)
}

fn load(users: &mut Table<u64, String>, lines: &[String]) -> usize {
    let rows = par_map(lines, |l| { users.insert(parse_row(l).0, parse_row(l).1); parse_row(l) });
    for (id, name) in rows.into_iter() {
        users.insert(id, name);
    }
    users.len()
}

fn main() {
    let root = root();
    let lines: Vec<String> = ["1:ada", "2:bob", "3:eve", "2:robert"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut users: Table<u64, String> = root.table();
    let n = load(&mut users, &lines);
    let who = users.get(&2).cloned().unwrap_or_default();
    root.console.println(&format!("{} users, 2 is {}", n, who));
}
