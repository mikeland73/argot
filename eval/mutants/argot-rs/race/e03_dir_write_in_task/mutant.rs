use argot_std::prelude::*;

fn line_count(dir: &DirRead, name: &String) -> usize {
    dir.read_to_string(name).map(|t| t.lines().count()).unwrap_or(0)
}

fn count_lines(dir: &Dir, names: &[String]) -> Result<usize, IoError> {
    let ro = dir.read_only();
    let counts = par_map(names, |n| { let c = line_count(&ro, n); let _ = dir.write("lines.total", &c.to_string()); c });
    let total: usize = counts.iter().sum();
    dir.write("lines.total", &total.to_string())?;
    Ok(total)
}

fn main() {
    let root = root();
    let _ = root.dir.write("a.txt", "one\ntwo\nthree\n");
    let _ = root.dir.write("b.txt", "four\n");
    let names = vec!["a.txt".to_string(), "b.txt".to_string(), "missing".to_string()];
    let total = count_lines(&root.dir, &names).unwrap_or(0);
    let saved = root.dir.read_to_string("lines.total").unwrap_or_default();
    root.console.println(&format!("{} lines (saved {})", total, saved));
}
