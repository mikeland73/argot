//! A buffer that keeps the most recent `capacity` values.
//!
//! Exported: `new`, and `push`, `len`, `total` on the value it returns.  The
//! fields of `Bounded` and `evict_oldest` are private to this module.

use std::collections::VecDeque;

pub struct Bounded {
    capacity: usize,
    items: VecDeque<i64>,
}

pub fn new(capacity: usize) -> Bounded {
    Bounded {
        capacity,
        items: VecDeque::new(),
    }
}

impl Bounded {
    /// Adds `v`, evicting the oldest value first when the buffer is full.
    /// A buffer of capacity 0 keeps nothing.
    pub fn push(&mut self, v: i64) {
        if self.capacity == 0 {
            return;
        }
        if self.items.len() == self.capacity {
            self.evict_oldest();
        }
        self.items.push_back(v);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn total(&self) -> i64 {
        self.items.iter().sum()
    }

    fn evict_oldest(&mut self) {
        self.items.pop_front();
    }
}
