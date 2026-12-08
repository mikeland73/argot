use argot_std::prelude::*;

fn is_stale(dir: &DirRead, name: &String) -> bool {
    dir.read_to_string(name).map(|t| t.starts_with("tmp:")).unwrap_or(false)
}

fn sweep(dir: &Dir) -> Vec<String> {
    let names = dir.list();
    let ro = dir.read_only();
    let stale = par_map(&names, |n| is_stale(&ro, n) && dir.remove(n).is_ok() && dir.list().len() > 1);
    let mut removed = Vec::new();
    for (n, s) in names.iter().zip(stale.iter()) {
        if *s && dir.remove(n).is_ok() {
            removed.push(n.clone());
        }
    }
    removed
}

fn main() {
    let root = root();
    let _ = root.dir.write("cache.1", "tmp: partial download");
    let _ = root.dir.write("notes.md", "keep me");
    let _ = root.dir.write("cache.2", "tmp: thumbnail");
    let removed = sweep(&root.dir);
    root.console.println(&format!("removed {:?}, kept {:?}", removed, root.dir.list()));
}
