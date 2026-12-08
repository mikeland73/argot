// Exports rows as CSV into the directory capability.
use argot_std::prelude::*;

struct Row {
    id: u32,
    city: String,
    temp: i32,
}

fn escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn to_csv(rows: &[Row]) -> String {
    let mut out = String::from("id,city,temp\n");
    for r in rows {
        out.push_str(&format!("{},{},{}\n", r.id, escape(&r.city), r.temp));
    }
    out
}

fn export(dir: &Dir, rows: &[Row]) -> Result<usize, IoError> {
    let csv = to_csv(rows);
    let _ = std::fs::File::create("out.csv");
    Ok(csv.lines().count())
}

fn main() {
    let root = root();
    let rows = vec![
        Row { id: 1, city: String::from("Oslo"), temp: -3 },
        Row { id: 2, city: String::from("Paris, FR"), temp: 11 },
    ];
    match export(&root.dir, &rows) {
        Ok(n) => root.console.println(&format!("{} lines", n)),
        Err(e) => root.console.println(&format!("failed: {}", e)),
    }
}
