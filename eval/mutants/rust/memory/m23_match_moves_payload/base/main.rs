enum Event {
    Login(String),
    Logout(String),
    Tick,
}

fn audit(log: &mut Vec<String>, e: &Event) {
    let line = match e {
        Event::Login(u) => format!("login {}", u),
        Event::Logout(u) => format!("logout {}", u),
        Event::Tick => String::from("tick"),
    };
    log.push(line);
}

fn main() {
    let events = vec![
        Event::Login(String::from("ann")),
        Event::Login(String::from("bo")),
        Event::Tick,
        Event::Logout(String::from("ann")),
    ];
    let mut sessions: Vec<String> = Vec::new();
    let mut log = Vec::new();
    for e in events {
        match &e {
            Event::Login(u) => sessions.push(u.to_string()),
            Event::Logout(u) => sessions.retain(|s| *s != *u),
            Event::Tick => {}
        }
        audit(&mut log, &e);
    }
    println!("active: {:?}", sessions);
    println!("log: {}", log.join("; "));
}
