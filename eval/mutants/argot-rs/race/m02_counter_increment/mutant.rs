use argot_std::prelude::*;

fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 1;
    }
    true
}

fn count_primes(xs: &[u64]) -> u64 {
    let mut count = 0u64;
    let flags = par_map(xs, |x| { if is_prime(*x) { count += 1; } is_prime(*x) });
    for f in flags.iter() {
        if *f {
            count += 1;
        }
    }
    count
}

fn main() {
    let root = root();
    let xs: Vec<u64> = (1..=50).collect();
    root.console.println(&format!("primes: {}", count_primes(&xs)));
}
