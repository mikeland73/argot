// standard error is a separate stream with its own effect; stdout carries only what println wrote
// mode: run
// expect: ACCEPT
// stdin: out hello\nerr something broke\nout again\n
// expect-exit: 0
// expect-stdout-is: hello\nagain\nout 2 err 1\n
// expect-stderr: something broke
// expect-stderr-lacks: hello
use argot_std::prelude::*;

fn main() {
    let root = root();
    let (mut out, mut err) = (0, 0);
    while let Some(line) = root.console.read_line() {
        match line.split_once(' ') {
            Some(("out", msg)) => {
                root.console.println(msg);
                out += 1;
            }
            Some(("err", msg)) => {
                root.console.eprintln(msg);
                err += 1;
            }
            _ => {}
        }
    }
    root.console.println(&format!("out {} err {}", out, err));
}
