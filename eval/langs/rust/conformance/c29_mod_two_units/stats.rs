//! Statistics over a slice of integers.  Both functions return `None` for an
//! empty slice.

/// The mean rounded towards negative infinity.
pub fn mean_floor(xs: &[i64]) -> Option<i64> {
    if xs.is_empty() {
        return None;
    }
    let sum: i64 = xs.iter().sum();
    Some(sum.div_euclid(xs.len() as i64))
}

/// The largest value minus the smallest.
pub fn spread(xs: &[i64]) -> Option<i64> {
    let max = xs.iter().max()?;
    let min = xs.iter().min()?;
    Some(max - min)
}
