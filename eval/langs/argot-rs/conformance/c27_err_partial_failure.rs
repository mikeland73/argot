// c27_err_partial_failure: each line is a batch applied all-or-nothing to a
// balance that may never go negative.  A batch works on a trial copy; the
// account is only replaced when the whole batch succeeds.
use argot_std::prelude::*;

/// The balance after the whole batch, or None if the batch must be undone
/// (an entry would make the balance negative, overflow it, or is not an integer).
fn apply_batch(balance: i64, batch: &str) -> Option<i64> {
    let mut trial = balance;
    for word in batch.split_whitespace() {
        let x = word.parse::<i64>().ok()?;
        trial = trial.checked_add(x)?;
        if trial < 0 {
            return None;
        }
    }
    Some(trial)
}

fn main() {
    let root = root();
    let mut balance: i64 = 0;
    let mut applied: u64 = 0;
    let mut rejected: u64 = 0;
    while let Some(line) = root.console.read_line() {
        match apply_batch(balance, &line) {
            Some(b) => {
                balance = b;
                applied += 1;
                root.console.println(&balance.to_string());
            }
            None => {
                rejected += 1;
                root.console.println("rolled back");
            }
        }
    }
    root.console.println(&format!("final {} applied {} rejected {}", balance, applied, rejected));
}
