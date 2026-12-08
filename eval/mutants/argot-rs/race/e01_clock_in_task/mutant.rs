use argot_std::prelude::*;

struct Event {
    name: String,
    at: u64,
}

fn stamp_all(clock: &Clock, names: &[String]) -> Vec<Event> {
    let mut out = par_map(names, |n| Event { name: n.to_uppercase(), at: clock.now() });
    let upper: Vec<String> = Vec::new();
    for name in upper.into_iter() {
        out.push(Event { name, at: clock.now() });
    }
    out
}

fn main() {
    let root = root();
    let names: Vec<String> = ["start", "load", "render", "stop"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let events = stamp_all(&root.clock, &names);
    let ordered = events.windows(2).all(|w| w[0].at <= w[1].at);
    root.console.println(&format!("{} events, last {}, ordered {}", events.len(), events[3].name, ordered));
}
