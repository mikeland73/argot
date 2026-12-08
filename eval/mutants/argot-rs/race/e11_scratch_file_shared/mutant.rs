use argot_std::prelude::*;

fn expand(template: &String, who: &str) -> String {
    template.replace("{name}", who)
}

fn render_all(dir: &Dir, who: &str, templates: &[String]) -> Vec<String> {
    let pages = par_map(templates, |t| { let _ = dir.write("scratch", &expand(t, who)); dir.read_to_string("scratch").unwrap_or_default() });
    for (i, p) in pages.iter().enumerate() {
        let _ = dir.write(&format!("page{}.txt", i), p);
    }
    pages
}

fn main() {
    let root = root();
    let templates: Vec<String> = ["Dear {name},", "Invoice for {name}", "Bye {name}!"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let pages = render_all(&root.dir, "Ada", &templates);
    root.console.println(&format!("{} | files: {}", pages.join(" | "), root.dir.list().len()));
}
