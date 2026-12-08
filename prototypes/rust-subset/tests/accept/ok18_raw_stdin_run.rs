// raw stdin: read_line_raw keeps the terminator, read_bytes returns the rest unchanged
// mode: run
// expect: ACCEPT
// stdin: alpha\n\nbeta gamma\nlast
// expect-exit: 0
// expect-stdout-is: alpha 6 true\n 1 true\nrest 15 bytes, 1 newlines, ends with newline: false\nlast line: last\n
use argot_std::prelude::*;

fn main() {
    let root = root();
    let console = &root.console;
    for _ in 0..2 {
        let line = console.read_line_raw().unwrap_or_default();
        console.println(&format!("{} {} {}", line.trim_end(), line.len(), line.ends_with('\n')));
    }
    let rest = console.read_bytes();
    let newlines = rest.iter().filter(|b| **b == b'\n').count();
    console.println(&format!("rest {} bytes, {} newlines, ends with newline: {}", rest.len(), newlines, rest.ends_with(b"\n")));
    let text = String::from_utf8_lossy(&rest);
    console.println(&format!("last line: {}", text.rsplit('\n').next().unwrap_or("")));
    // end of input: nothing more of either kind
    if console.read_line_raw().is_some() || !console.read_bytes().is_empty() {
        console.println("unexpected input after the end");
    }
}
