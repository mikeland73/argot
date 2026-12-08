use argot_std::prelude::*;

fn frame(msg: &String) -> Vec<u8> {
    let body = msg.as_bytes();
    let mut out = vec![body.len() as u8];
    out.extend_from_slice(body);
    out
}

fn broadcast(net: &Net, msgs: &[String]) -> usize {
    let frames = par_map(msgs, |m| { let _ = net.send("hub.example", &frame(m)); frame(m) });
    let mut sent = 0;
    for f in frames.iter() {
        if net.send("hub.example", f).is_ok() {
            sent += 1;
        }
    }
    sent
}

fn main() {
    let root = root();
    let msgs: Vec<String> = ["ping", "status?", "bye"].iter().map(|s| s.to_string()).collect();
    let n = broadcast(&root.net, &msgs);
    let first = root.net.sent().first().map(|p| p.1.len()).unwrap_or(0);
    root.console.println(&format!("sent {} first frame {} bytes", n, first));
}
