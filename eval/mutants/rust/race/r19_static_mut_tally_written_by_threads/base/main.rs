use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

static BYTES_SEEN: AtomicU64 = AtomicU64::new(0);

fn record(packet: &[u8]) {
    BYTES_SEEN.fetch_add(packet.len() as u64, Ordering::SeqCst);
}

fn main() {
    let streams: [&[&[u8]]; 2] = [&[b"GET /", b"Host: a"], &[b"PUT /item/9", b"x"]];
    let handles: Vec<_> = streams
        .into_iter()
        .map(|packets| {
            thread::spawn(move || {
                for p in packets {
                    record(p);
                }
                packets.len()
            })
        })
        .collect();
    let packets: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
    println!("packets {}", packets);
    println!("bytes {}", BYTES_SEEN.load(Ordering::SeqCst));
}
