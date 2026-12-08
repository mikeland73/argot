use std::mem;

struct Pane {
    title: String,
    lines: Vec<String>,
}

struct Editor {
    left: Pane,
    right: Pane,
}

fn exchange(a: &mut Pane, b: &mut Pane) {
    mem::swap(&mut a.lines, &mut b.lines);
    a.title.push('*');
    b.title.push('*');
}

fn main() {
    let mut ed = Editor {
        left: Pane { title: String::from("notes"), lines: vec![String::from("todo")] },
        right: Pane { title: String::from("log"), lines: vec![String::from("boot"), String::from("ready")] },
    };
    exchange(&mut ed.left, &mut ed.right);
    for p in [&ed.left, &ed.right] {
        println!("{}: {}", p.title, p.lines.join(","));
    }
    println!("lines {}", ed.left.lines.len() + ed.right.lines.len());
}
