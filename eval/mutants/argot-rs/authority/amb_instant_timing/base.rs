// Times a prime sieve with the clock capability and reports ticks used.
use argot_std::prelude::*;

fn sieve(limit: usize) -> Vec<usize> {
    let mut is_prime = vec![true; limit + 1];
    let mut primes = Vec::new();
    for n in 2..=limit {
        if !is_prime[n] {
            continue;
        }
        primes.push(n);
        let mut m = n * n;
        while m <= limit {
            is_prime[m] = false;
            m += n;
        }
    }
    primes
}

fn timed(clock: &Clock, limit: usize) -> (usize, u64) {
    let t0 = clock.now();
    let primes = sieve(limit);
    let dt = clock.now() - t0;
    (primes.len(), dt)
}

fn main() {
    let root = root();
    let (count, ticks) = timed(&root.clock, 100);
    root.console.println(&format!("{} primes in {} tick(s)", count, ticks));
}
