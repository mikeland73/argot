// the Stage 0 additions, used as intended: exit status, raw stdin, stderr, in-memory directory
// expect: ACCEPT
// expect-effects: warn = {console.err(console)}
// expect-effects: slurp = {console.read(console)}
// expect-effects: finish = {proc.exit(exit)}
// expect-effects: scratch = {fs.read(dir), fs.write(dir)}
// expect-effects: echo = {console.write(console)}
// expect-effects: main = {console.err, console.read, console.write, fs.read, fs.write, proc.exit, root.mint}
use argot_std::prelude::*;

fn warn(console: &Console, msg: &str) {
    console.eprintln(&format!("warning: {}", msg));
}

fn slurp(console: &Console) -> (usize, usize) {
    let first = console.read_line_raw().unwrap_or_default();
    let rest = console.read_bytes();
    (first.len(), rest.len())
}

fn finish(exit: &Exit, failures: usize) -> Status {
    if failures == 0 {
        return exit.ok();
    }
    let wanted = u8::try_from(failures).unwrap_or(u8::MAX);
    if Exit::is_reserved(wanted) {
        return exit.fail();
    }
    match exit.code(wanted) {
        Some(status) => status,
        None => exit.fail(),
    }
}

fn scratch(dir: &Dir, text: &str) -> usize {
    let _ = dir.write("note.txt", text);
    dir.read_to_string("note.txt").map(|t| t.len()).unwrap_or(0)
}

fn echo(console: &Console, text: &str) {
    console.print(text);
    console.println("");
}

fn main() -> Status {
    let root = root();
    let (a, b) = slurp(&root.console);
    if a + b == 0 {
        warn(&root.console, "empty input");
    }
    let n = scratch(&root.mem_dir(), "hello");
    echo(&root.console, &format!("{} {} {}", a, b, n));
    finish(&root.exit, if n == 5 { 0 } else { 2 })
}
