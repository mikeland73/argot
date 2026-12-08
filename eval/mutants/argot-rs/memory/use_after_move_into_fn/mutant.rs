// Sums and consumes a batch of packet sizes.
use argot_std::prelude::*;

fn drain_total(mut packets: Vec<u32>) -> u32 {
    let mut total = 0;
    while let Some(p) = packets.pop() {
        total += p;
    }
    total
}

fn main() {
    let root = root();
    let mut packets: Vec<u32> = Vec::new();
    while let Some(line) = root.console.read_line() {
        if let Ok(n) = line.trim().parse::<u32>() {
            packets.push(n);
        }
    }
    let n = packets.len();
    let total = drain_total(packets);
    root.console.println(&format!("{} packets", packets.len()));
    root.console.println(&format!("{} bytes", total));
}
