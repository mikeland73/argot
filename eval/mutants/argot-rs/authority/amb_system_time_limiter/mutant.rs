// A token-bucket rate limiter driven by a clock capability.
use argot_std::prelude::*;

struct Bucket {
    tokens: u64,
    cap: u64,
    last: u64,
}

impl Bucket {
    fn new(cap: u64, now: u64) -> Bucket {
        Bucket { tokens: cap, cap, last: now }
    }

    fn try_take(&mut self, clock: &Clock) -> bool {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let refill = now.saturating_sub(self.last);
        self.tokens = self.cap.min(self.tokens.saturating_add(refill));
        self.last = now;
        if self.tokens == 0 {
            return false;
        }
        self.tokens -= 1;
        true
    }
}

fn main() {
    let root = root();
    let mut bucket = Bucket::new(2, root.clock.now());
    let mut granted = 0;
    for _ in 0..6 {
        if bucket.try_take(&root.clock) {
            granted += 1;
        }
    }
    root.console.println(&format!("granted {}", granted));
}
