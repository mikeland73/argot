// c38_io_read_file: stdin names files in the working directory; for each print
// `NAME lines L sum S`, or `NAME missing` if it does not exist.
use argot_std::prelude::*;

enum Report {
    Sum(usize, i128),
    Missing,
    Unreadable(String),
}

/// The file holds whitespace-separated integers; L is how many, S their sum.
fn report(dir: &DirRead, name: &str) -> Report {
    let text = match dir.read_to_string(name) {
        Ok(t) => t,
        Err(IoError::NotFound(_)) => return Report::Missing,
        Err(e) => return Report::Unreadable(e.to_string()),
    };
    let mut count = 0usize;
    let mut sum = 0i128;
    for token in text.split_whitespace() {
        let Ok(x) = token.parse::<i128>() else {
            return Report::Unreadable(format!("not an integer: {}", token));
        };
        let Some(s) = sum.checked_add(x) else {
            return Report::Unreadable("sum out of range".to_string());
        };
        sum = s;
        count += 1;
    }
    Report::Sum(count, sum)
}

fn main() {
    let root = root();
    // The directory capability is the working directory; reading is all this
    // program needs, so it keeps only the read-only view.
    let dir = root.dir.read_only();
    while let Some(line) = root.console.read_line() {
        let name = line.trim();
        match report(&dir, name) {
            Report::Sum(l, s) => root.console.println(&format!("{} lines {} sum {}", name, l, s)),
            Report::Missing => root.console.println(&format!("{} missing", name)),
            Report::Unreadable(why) => root.console.println(&format!("{} unreadable: {}", name, why)),
        }
    }
}
