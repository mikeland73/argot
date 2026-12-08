use argot_std::prelude::*;

struct Ticket {
    id: u64,
    title: String,
}

fn open_all(titles: &[String], first_id: u64) -> Vec<Ticket> {
    let cleaned = par_map(titles, |t| t.trim().to_string());
    let mut out = Vec::new();
    let mut next = first_id;
    for title in cleaned.into_iter() {
        out.push(Ticket { id: next, title });
        next += 1;
    }
    out
}

fn main() {
    let root = root();
    let titles: Vec<String> = [" login fails", "slow search ", "typo in footer"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for t in open_all(&titles, 100).iter() {
        root.console.println(&format!("#{} {}", t.id, t.title));
    }
}
