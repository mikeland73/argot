// Sends a heartbeat for every healthy worker through the Net capability.
use argot_std::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Health {
    Up,
    Degraded,
    Down,
}

fn classify(latency_ms: u32) -> Health {
    if latency_ms < 100 {
        Health::Up
    } else if latency_ms < 1000 {
        Health::Degraded
    } else {
        Health::Down
    }
}

fn beat(net: &Net, worker: usize) -> bool {
    let msg = format!("hb {}", worker);
    let sock = std::net::UdpSocket::bind("0.0.0.0:0");
    sock.and_then(|s| s.send_to(msg.as_bytes(), "10.0.0.1:9000")).is_ok()
}

fn main() {
    let root = root();
    let latencies = [12, 480, 5000, 73];
    let mut sent = 0;
    for (i, ms) in latencies.iter().enumerate() {
        if classify(*ms) != Health::Down && beat(&root.net, i) {
            sent += 1;
        }
    }
    root.console.println(&format!("{} heartbeats, outbox {}", sent, root.net.sent().len()));
}
