// root().dir is the working directory: real reads, writes, removal, sorted listing, a Sync read-only view
// mode: run
// expect: ACCEPT
// fixture-file: zeta.txt 1\n2\n3\n
// fixture-file: alpha.txt 40\n
// fixture-dir: sub
// fixture-file: sub/inner.txt deep
// expect-exit: 0
// expect-stdout-is: ["alpha.txt", "zeta.txt"]\nalpha.txt 40\nzeta.txt 6\nmissing.txt missing\nsub/inner.txt: deep\n["alpha.txt", "out.txt"]\nout.txt: total 46\n
// expect-file: out.txt total 46\n
// expect-file: sub/copy.txt deep
// expect-file: alpha.txt 40\n
// expect-no-file: zeta.txt
use argot_std::prelude::*;

fn sum(dir: &DirRead, name: &String) -> Result<i64, IoError> {
    let text = dir.read_to_string(name)?;
    Ok(text.split_whitespace().filter_map(|t| t.parse::<i64>().ok()).sum())
}

fn main() {
    let root = root();
    let console = &root.console;
    let ro = root.dir.read_only();
    let mut names = ro.list();
    console.println(&format!("{:?}", names));
    names.push("missing.txt".to_string());
    let sums = par_map(&names, |n| sum(&ro, n));
    let mut total = 0;
    for (name, s) in names.iter().zip(sums) {
        match s {
            Ok(v) => {
                total += v;
                console.println(&format!("{} {}", name, v));
            }
            Err(IoError::NotFound(_)) => console.println(&format!("{} missing", name)),
            Err(e) => console.println(&format!("{} {}", name, e)),
        }
    }
    let inner = root.dir.read_to_string("sub/inner.txt").unwrap_or_default();
    console.println(&format!("sub/inner.txt: {}", inner));
    let _ = root.dir.write("sub/copy.txt", &inner);
    let _ = root.dir.write("out.txt", &format!("total {}\n", total));
    let _ = root.dir.remove("zeta.txt");
    console.println(&format!("{:?}", root.dir.list()));
    console.print(&format!("out.txt: {}", ro.read_to_string("out.txt").unwrap_or_default()));
}
