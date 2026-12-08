use argot_std::prelude::*;

fn matches(line: &String, needle: &str) -> bool {
    line.to_lowercase().contains(needle)
}

fn hits(lines: &[String], needle: &str) -> Vec<bool> {
    let found = std::sync::atomic::AtomicBool::new(false);
    par_map(lines, |l| !found.load(std::sync::atomic::Ordering::SeqCst) && matches(l, needle) && !found.swap(true, std::sync::atomic::Ordering::SeqCst))
}

fn first_hit(lines: &[String], needle: &str) -> Option<usize> {
    hits(lines, needle).iter().position(|h| *h)
}

fn main() {
    let root = root();
    let lines: Vec<String> = ["INFO boot", "WARN disk 91%", "ERROR disk full", "INFO retry", "ERROR timeout"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let all = hits(&lines, "error");
    root.console.println(&format!("{:?} first {:?}", all, first_hit(&lines, "error")));
}
