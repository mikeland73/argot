use argot_std::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Health {
    Ok,
    Degraded,
    Down,
}

fn probe(latency_ms: &u32) -> Health {
    match *latency_ms {
        0..=199 => Health::Ok,
        200..=999 => Health::Degraded,
        _ => Health::Down,
    }
}

fn overall(latencies: &[u32]) -> Health {
    let mut status = Health::Ok;
    let each = par_map(latencies, |l| { if probe(l) != Health::Ok { status = probe(l); } probe(l) });
    for h in each.iter() {
        if *h == Health::Down || (*h == Health::Degraded && status == Health::Ok) {
            status = *h;
        }
    }
    status
}

fn main() {
    let root = root();
    root.console.println(&format!("{:?}", overall(&[120, 80, 450, 95])));
    root.console.println(&format!("{:?}", overall(&[120, 2500, 450])));
}
