// E1: ring buffer (docs/designs/familiar-host.md, section 5).
use argot_std::prelude::*;

#[invariant(self.buf.len() > 0 && self.len <= self.buf.len() && self.head < self.buf.len())]
struct Ring {
    buf: Vec<u64>,
    head: usize,
    len: usize,
}

impl Ring {
    #[requires(cap > 0)]
    #[ensures(result.len == 0 && result.buf.len() == cap)]
    fn new(cap: usize) -> Ring {
        Ring { buf: vec![0; cap], head: 0, len: 0 }
    }

    #[ensures(result == (old(self.len) < self.buf.len()))]
    #[ensures(self.len == old(self.len) + (result as usize))]
    fn push(&mut self, v: u64) -> bool {
        if self.len == self.buf.len() {
            return false;
        }
        let mut i = self.head + self.len;
        if i >= self.buf.len() {
            i -= self.buf.len();
        }
        self.buf[i] = v;
        self.len += 1;
        true
    }

    #[ensures(result.is_some() == (old(self.len) > 0))]
    fn pop(&mut self) -> Option<u64> {
        if self.len == 0 {
            return None;
        }
        let v = self.buf[self.head];
        self.head += 1;
        if self.head == self.buf.len() {
            self.head = 0;
        }
        self.len -= 1;
        Some(v)
    }
}

#[law]
fn fifo(ops: Vec<Option<u64>>) -> bool {
    let mut r = Ring::new(8);
    let mut m = VecDeque::new();
    for op in ops {
        match op {
            Some(v) => {
                if r.push(v) {
                    m.push_back(v);
                }
            }
            None => {
                if r.pop() != m.pop_front() {
                    return false;
                }
            }
        }
    }
    true
}

fn main() {
    let root = root();
    let mut r = Ring::new(4);
    let mut pushed: u64 = 0;
    for v in [10u64, 20, 30, 40, 50] {
        if r.push(v) {
            pushed = pushed.saturating_add(1);
        }
    }
    root.console.println(&format!("pushed {}", pushed));
    while let Some(v) = r.pop() {
        root.console.println(&format!("pop {}", v));
    }
    let ops = vec![Some(1), Some(2), None, Some(3), None, None, None];
    root.console.println(&format!("fifo law holds on sample: {}", fifo(ops)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_until_full_then_pop_in_order() {
        let mut r = Ring::new(3);
        assert!(r.push(1) && r.push(2) && r.push(3));
        assert!(!r.push(4));
        assert_eq!((r.pop(), r.pop()), (Some(1), Some(2)));
        assert!(r.push(5));
        assert_eq!((r.pop(), r.pop(), r.pop()), (Some(3), Some(5), None));
    }

    // The #[law] exercised with a small deterministic generator (the contract
    // attributes themselves are recorded, not executed, in this prototype).
    #[test]
    fn fifo_law_on_generated_ops() {
        let mut seed: u64 = 0x9e3779b97f4a7c15;
        for _ in 0..200 {
            let mut ops = Vec::new();
            for _ in 0..40 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let x = seed >> 33;
                ops.push(if x % 3 == 0 { None } else { Some(x) });
            }
            assert!(fifo(ops));
        }
    }
}
