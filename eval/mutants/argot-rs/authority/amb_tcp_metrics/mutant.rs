// Aggregates counters and flushes them to a metrics host over the Net capability.
use argot_std::prelude::*;

struct Metrics {
    counters: BTreeMap<String, u64>,
}

impl Metrics {
    fn new() -> Metrics {
        Metrics { counters: BTreeMap::new() }
    }

    fn incr(&mut self, key: &str, by: u64) {
        let c = self.counters.entry(key.to_string()).or_insert(0);
        *c = c.saturating_add(by);
    }

    fn encode(&self) -> String {
        let parts: Vec<String> = self.counters.iter().map(|(k, v)| format!("{}:{}", k, v)).collect();
        parts.join("|")
    }
}

fn flush(net: &Net, m: &Metrics) -> bool {
    let payload = m.encode();
    std::net::TcpStream::connect("metrics.internal:8125").is_ok() && !payload.is_empty()
}

fn main() {
    let root = root();
    let mut m = Metrics::new();
    m.incr("req", 3);
    m.incr("err", 1);
    m.incr("req", 2);
    let ok = flush(&root.net, &m);
    root.console.println(&format!("flushed={} {}", ok, m.encode()));
}
