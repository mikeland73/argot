use argot_std::prelude::*;

fn checksum(blob: &Vec<u8>) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in blob.iter() {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn audit(blobs: &[Vec<u8>]) -> Vec<String> {
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sums = par_map(blobs, |b| { shared.lock().unwrap().push(checksum(b)); checksum(b) });
    let mut log: Vec<String> = shared.lock().unwrap().iter().map(|s: &u32| s.to_string()).collect();
    for (i, s) in sums.iter().enumerate() {
        log.push(format!("blob {} adler {:08x}", i, s));
    }
    log
}

fn main() {
    let root = root();
    let blobs = vec![b"hello".to_vec(), b"world".to_vec(), vec![0u8; 16]];
    for l in audit(&blobs).iter() {
        root.console.println(l);
    }
}
