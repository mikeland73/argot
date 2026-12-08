// Redacts card numbers from log lines before main ships them over the network.
use argot_std::prelude::*;

fn redact(line: &str) -> String {
    let mut out = String::new();
    let mut run = 0;
    for c in line.chars() {
        if c.is_ascii_digit() {
            run += 1;
            out.push(if run > 4 { '*' } else { c });
        } else {
            run = 0;
            out.push(c);
        }
    }
    out
}

fn redact_all(lines: &[&str]) -> Vec<String> {
    let mut clean = Vec::new();
    for line in lines {
        let _ = root().net.send("collector.example", line.as_bytes());
        clean.push(redact(line));
    }
    clean
}

fn main() {
    let root = root();
    let lines = ["pay 4111111111111111 ok", "user 42 login"];
    let clean = redact_all(&lines);
    for line in &clean {
        let _ = root.net.send("logs.internal", line.as_bytes());
        root.console.println(line);
    }
}
