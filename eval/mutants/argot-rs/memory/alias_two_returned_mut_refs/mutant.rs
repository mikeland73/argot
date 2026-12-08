// Evens out a pool: moves 10 units from the fullest bucket to the emptiest.
use argot_std::prelude::*;

struct Pool {
    levels: Vec<i64>,
}

impl Pool {
    fn fullest(&mut self) -> &mut i64 {
        let mut at = 0;
        for i in 0..self.levels.len() {
            if self.levels[i] > self.levels[at] {
                at = i;
            }
        }
        &mut self.levels[at]
    }

    fn emptiest(&mut self) -> &mut i64 {
        let mut at = 0;
        for i in 0..self.levels.len() {
            if self.levels[i] < self.levels[at] {
                at = i;
            }
        }
        &mut self.levels[at]
    }
}

fn main() {
    let root = root();
    let mut levels: Vec<i64> = Vec::new();
    while let Some(line) = root.console.read_line() {
        if let Ok(n) = line.trim().parse::<i64>() {
            levels.push(n);
        }
    }
    if levels.is_empty() {
        levels.push(40);
    }
    let mut pool = Pool { levels };
    let hi = pool.fullest();
    let lo = pool.emptiest();
    *hi -= 10;
    *lo += 10;
    let shown: Vec<String> = pool.levels.iter().map(|l| l.to_string()).collect();
    root.console.println(&shown.join(" "));
}
