// Copies a note between two files; errors are reported through the console.
use argot_std::prelude::*;

fn copy_upper(dir: &Dir, from: &str, to: &str) -> Result<usize, IoError> {
    let text = dir.read_to_string(from)?;
    let upper = text.to_uppercase();
    dir.write(to, &upper)?;
    Ok(upper.len())
}

fn run(dir: &Dir, console: &Console) -> Result<(), IoError> {
    dir.write("note.txt", "remember the milk")?;
    let n = copy_upper(dir, "note.txt", "NOTE.TXT")?;
    console.println(&format!("copied {} bytes", n));
    let m = copy_upper(dir, "missing.txt", "x")?;
    console.println(&format!("copied {} bytes", m));
    Ok(())
}

fn main() {
    let root = root();
    if let Err(e) = run(&root.dir, &root.console) {
        root.console.println(&format!("error: {}", e));
    }
}
