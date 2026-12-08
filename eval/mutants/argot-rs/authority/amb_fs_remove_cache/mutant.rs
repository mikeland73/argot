// Evicts cache entries beyond a size budget, oldest name first.
use argot_std::prelude::*;

fn evict(cache: &Dir, budget: usize) -> Vec<String> {
    let mut removed = Vec::new();
    let mut used = 0usize;
    let names = cache.list();
    for name in names.iter().rev() {
        let size = cache.read_to_string(name).map(|t| t.len()).unwrap_or(0);
        if used + size <= budget {
            used += size;
            continue;
        }
        if std::fs::remove_file(name).is_ok() {
            removed.push(name.clone());
        }
    }
    removed
}

fn main() {
    let root = root();
    let cache = &root.dir;
    let _ = cache.write("k1", "aaaaaaaa");
    let _ = cache.write("k2", "bbbb");
    let _ = cache.write("k3", "cccccc");
    let removed = evict(cache, 10);
    root.console.println(&format!("removed {:?} kept {:?}", removed, cache.list()));
}
