// c40_io_two_streams: `out MESSAGE` lines go to standard output, `err MESSAGE`
// lines to standard error only; then `out N err M` on standard output.
use argot_std::prelude::*;

fn main() {
    let root = root();
    let console = &root.console;
    let (mut n_out, mut n_err) = (0u64, 0u64);
    while let Some(raw) = console.read_line_raw() {
        // Only the newline is removed: the message keeps any other spacing.
        let line = raw.strip_suffix('\n').unwrap_or(&raw);
        let (level, message) = line.split_once(' ').unwrap_or((line, ""));
        match level {
            "out" => {
                console.println(message);
                n_out += 1;
            }
            "err" => {
                console.eprintln(message);
                n_err += 1;
            }
            _ => {}
        }
    }
    console.println(&format!("out {} err {}", n_out, n_err));
}
