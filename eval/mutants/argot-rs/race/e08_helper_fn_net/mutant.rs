use argot_std::prelude::*;

fn digest(body: &String) -> u64 {
    let mut h = 1469598103934665603u64;
    for b in body.bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    h
}

fn announce(net: &Net, body: &String) -> u64 {
    let d = digest(body);
    let _ = net.send("mirror.example", &d.to_be_bytes());
    d
}

fn publish(net: &Net, bodies: &[String]) -> Vec<u64> {
    let digests = par_map(bodies, |b| announce(net, b));
    for b in bodies.iter() {
        announce(net, b);
    }
    digests
}

fn main() {
    let root = root();
    let bodies: Vec<String> = ["v1 notes", "v2 notes", "v3 notes"].iter().map(|s| s.to_string()).collect();
    let d = publish(&root.net, &bodies);
    root.console.println(&format!("{} digests, {} packets, low byte {}", d.len(), root.net.sent().len(), d[0] % 256));
}
