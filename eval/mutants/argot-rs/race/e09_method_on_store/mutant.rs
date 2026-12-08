use argot_std::prelude::*;

struct Store {
    dir: Dir,
    prefix: String,
}

fn key(prefix: &str, id: &u32) -> String {
    format!("{}/{:04}", prefix, id)
}

impl Store {
    fn save(&self, id: &u32, text: &str) -> bool {
        self.dir.write(&key(&self.prefix, id), text).is_ok()
    }
}

fn export(store: &Store, ids: &[u32]) -> usize {
    let prefix = store.prefix.clone();
    let keys = par_map(ids, |id| { store.save(id, "draft"); key(&prefix, id) });
    let mut ok = 0;
    for (id, k) in ids.iter().zip(keys.iter()) {
        if store.save(id, k) {
            ok += 1;
        }
    }
    ok
}

fn main() {
    let root = root();
    let store = Store { dir: root.dir, prefix: "orders".to_string() };
    let n = export(&store, &[7, 19, 204]);
    root.console.println(&format!("{} exported: {}", n, store.dir.list().join(" ")));
}
