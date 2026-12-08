use std::sync::mpsc;
use std::thread;

fn main() {
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let worker = thread::spawn(move || {
        let mut bytes = 0;
        for mut frame in rx {
            frame.reverse();
            bytes += frame.len();
        }
        bytes
    });
    let mut frame = vec![1u8, 2, 3];
    tx.send(frame.clone()).unwrap();
    frame.push(4);
    tx.send(frame).unwrap();
    drop(tx);
    let bytes = worker.join().unwrap();
    println!("worker handled {} bytes", bytes);
}
