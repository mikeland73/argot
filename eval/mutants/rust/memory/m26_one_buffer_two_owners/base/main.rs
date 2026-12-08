#[derive(Clone)]
struct Buffer {
    bytes: Vec<u8>,
}

struct Reader {
    buf: Buffer,
    pos: usize,
}

struct Writer {
    buf: Buffer,
}

impl Reader {
    fn next(&mut self) -> Option<u8> {
        let b = self.buf.bytes.get(self.pos).copied();
        self.pos += 1;
        b
    }
}

fn main() {
    let shared = Buffer { bytes: vec![104, 105] };
    let mut r = Reader { buf: shared.clone(), pos: 0 };
    let mut w = Writer { buf: shared };
    w.buf.bytes.push(33);
    println!("read {:?} {:?} {:?}", r.next(), r.next(), r.next());
    println!("writer holds {} bytes", w.buf.bytes.len());
}
