fn first_word(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

fn arg_count(s: &str) -> usize {
    s.split_whitespace().count().saturating_sub(1)
}

fn main() {
    let mut line = String::from("deploy service-a now");
    let args = arg_count(&line);
    let cmd = first_word(&line).to_string();
    line.clear();
    line.push_str("idle");
    println!("command: {}", cmd);
    println!("args: {}", args);
    println!("buffer now: {}", line);
    if cmd == "deploy" {
        println!("deploying");
    }
}
