struct Outbox {
    sent: Vec<String>,
}

impl Outbox {
    fn send(&mut self, msg: String) {
        self.sent.push(msg);
    }
}

fn main() {
    let mut outbox = Outbox { sent: Vec::new() };
    let greeting = String::from("hello, world");
    outbox.send(greeting.clone());
    let shout = greeting.to_uppercase();
    outbox.send(shout);
    println!("original: {}", greeting);
    for (i, m) in outbox.sent.iter().enumerate() {
        println!("{}: {}", i, m);
    }
}
