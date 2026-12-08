// c39_io_write_then_read: write the input lines, upper-cased (ASCII) and in
// reverse order, to out.txt in the working directory; read it back, print it,
// then `wrote N bytes`.
use argot_std::prelude::*;

fn transform(input: &str) -> String {
    let mut lines: Vec<&str> = input.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let mut out = String::new();
    for line in lines.iter().rev() {
        out.push_str(&line.to_ascii_uppercase());
        out.push('\n');
    }
    out
}

/// Write the file, then read it back: what is printed is what is on disk.
fn round_trip(dir: &Dir, name: &str, text: &str) -> Result<String, IoError> {
    dir.write(name, text)?;
    dir.read_to_string(name)
}

fn main() -> Status {
    let root = root();
    let data = root.console.read_bytes();
    let text = transform(&String::from_utf8_lossy(&data));
    match round_trip(&root.dir, "out.txt", &text) {
        Ok(back) => {
            root.console.print(&back);
            root.console.println(&format!("wrote {} bytes", back.len()));
            root.exit.ok()
        }
        Err(e) => {
            root.console.eprintln(&format!("out.txt: {}", e));
            root.exit.fail()
        }
    }
}
