// Root::mem_dir: a scratch directory that touches no file system and shares nothing with root.dir
// mode: run
// expect: ACCEPT
// fixture-file: real.txt on disk
// expect-exit: 0
// expect-stdout-is: mem ["a.txt", "b.txt"] real ["real.txt"]\nmem sees real.txt: false, real sees a.txt: false\n
// expect-no-file: a.txt
// expect-no-file: b.txt
// expect-file: real.txt on disk
use argot_std::prelude::*;

fn main() {
    let root = root();
    let mem = root.mem_dir();
    let _ = mem.write("b.txt", "two");
    let _ = mem.write("a.txt", "one");
    root.console.println(&format!("mem {:?} real {:?}", mem.list(), root.dir.list()));
    root.console.println(&format!(
        "mem sees real.txt: {}, real sees a.txt: {}",
        mem.read_to_string("real.txt").is_ok(),
        root.dir.read_to_string("a.txt").is_ok()
    ));
}
