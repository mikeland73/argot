use std::io::{self, BufWriter, Read, Write};

fn main() -> io::Result<()> {
    let mut data = Vec::new();
    io::stdin().lock().read_to_end(&mut data)?;
    let text = std::str::from_utf8(&data)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // A final line without a newline still counts; a trailing newline does
    // not start another line.
    let body = text.strip_suffix('\n').unwrap_or(text);
    let mut out = BufWriter::new(io::stdout().lock());
    let mut lines = 0usize;
    if !text.is_empty() {
        for line in body.split('\n') {
            lines += 1;
            writeln!(out, "{lines}: {line}")?;
        }
    }
    writeln!(out, "lines {} bytes {}", lines, data.len())?;
    out.flush()
}
