// Tags every event of a batch with the batch label.
use argot_std::prelude::*;

struct Event {
    tag: String,
    code: u16,
}

fn main() {
    let root = root();
    let tag = String::from("batch-7");
    let codes: [u16; 3] = [200, 404, 500];
    let mut events: Vec<Event> = Vec::new();
    for c in codes.iter() {
        events.push(Event { tag: tag.clone(), code: *c });
    }
    for e in events.iter() {
        root.console.println(&format!("{} {}", e.tag, e.code));
    }
    root.console.println(&events.len().to_string());
}
