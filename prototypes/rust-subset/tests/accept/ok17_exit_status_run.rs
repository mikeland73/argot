// `fn main() -> Status`: the program ends with the status main returns, after everything it printed
// mode: run
// expect: ACCEPT
// stdin: 5\n10\n-3\n7\n
// expect-exit: 2
// expect-stdout-is: 5\n15\nfatal: line 3\n
use argot_std::prelude::*;

fn positive(line: &str) -> Option<u64> {
    let s = line.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok().filter(|n| *n > 0)
}

fn main() -> Status {
    let root = root();
    let mut total: u64 = 0;
    let mut n = 0usize;
    while let Some(line) = root.console.read_line() {
        n += 1;
        match positive(&line) {
            Some(x) => {
                total = total.saturating_add(x);
                root.console.println(&total.to_string());
            }
            None => {
                root.console.println(&format!("fatal: line {}", n));
                return match root.exit.code(2) {
                    Some(status) => status,
                    None => root.exit.fail(),
                };
            }
        }
    }
    root.exit.ok()
}
