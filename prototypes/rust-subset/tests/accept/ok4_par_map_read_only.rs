// par_map with read-only capabilities and pure work; the parent does the writing.
// expect: ACCEPT
// expect-effects: sizes = {fs.read(dir)}
// expect-effects: lookup_all = {table.read(users)}
// expect-effects: publish = {fs.read(dir), fs.write(dir), net.send(net)}
use argot_std::prelude::*;

fn sizes(dir: &DirRead, names: &[String]) -> Vec<usize> {
    par_map(names, |n| dir.read_to_string(n).map(|t| t.len()).unwrap_or(0))
}

fn lookup_all(users: &TableRead<u64, String>, ids: &[u64]) -> Vec<Option<String>> {
    par_map(ids, |id| users.get(id).cloned())
}

fn squares(xs: &[u64]) -> Vec<u64> {
    par_map(xs, |x| x.saturating_mul(*x))
}

fn publish(dir: &Dir, net: &Net, names: &[String]) -> Result<(), IoError> {
    let ro = dir.read_only();
    let lens = sizes(&ro, names);
    for (n, len) in names.iter().zip(lens.iter()) {
        dir.write(&format!("{}.len", n), &len.to_string())?;
        net.send("stats.example", n.as_bytes())?;
    }
    Ok(())
}

fn main() {
    let root = root();
    let names = vec!["a".to_string(), "b".to_string()];
    let _ = root.dir.write("a", "xx");
    let _ = root.dir.write("b", "yyyy");
    let mut t: Table<u64, String> = root.table();
    t.insert(1, "ada".to_string());
    let users = t.into_read();
    let r = publish(&root.dir, &root.net, &names);
    root.console.println(&format!("{:?} {:?} {:?}", r.is_ok(), lookup_all(&users, &[1, 2]), squares(&[1, 2, 3])));
}
