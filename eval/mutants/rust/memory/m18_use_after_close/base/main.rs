struct Conn {
    id: u32,
    log: Vec<String>,
}

impl Conn {
    fn send(&mut self, msg: &str) {
        self.log.push(format!("#{} {}", self.id, msg));
    }

    fn close(self) -> usize {
        for line in &self.log {
            println!("{}", line);
        }
        self.log.len()
    }
}

fn main() {
    let mut conn = Conn { id: 7, log: Vec::new() };
    conn.send("hello");
    conn.send("status?");
    conn.send("bye");
    let n = conn.close();
    println!("closed after {} messages", n);
}
