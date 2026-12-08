// Renders templates; the job context bundles a read-only view and a console.
use argot_std::prelude::*;

struct Job {
    templates: DirRead,
    console: Console,
}

fn save_output(out: &Dir, name: &str, text: &str) -> bool {
    out.write(name, text).is_ok()
}

fn render(template: &str, vars: &[(&str, &str)]) -> String {
    let mut text = template.to_string();
    for (k, v) in vars {
        text = text.replace(&format!("{{{}}}", k), v);
    }
    text
}

fn run(job: &Job, name: &str, vars: &[(&str, &str)]) -> Option<String> {
    let template = job.templates.read_to_string(name).ok()?;
    let text = render(&template, vars);
    job.console.println(&format!("rendered {} ({} bytes)", name, text.len()));
    save_output(&job.templates, name, &text);
    Some(text)
}

fn main() {
    let root = root();
    let _ = root.dir.write("hello.tpl", "Dear {name}, your order {id} shipped.");
    let job = Job { templates: root.dir.read_only(), console: root.console };
    if let Some(text) = run(&job, "hello.tpl", &[("name", "Ada"), ("id", "#17")]) {
        let ok = save_output(&root.dir, "hello.out", &text);
        job.console.println(&format!("{} saved={}", text, ok));
    }
}
