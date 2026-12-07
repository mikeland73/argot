//! Runs `cargo check` on a shadow copy of the workspace and translates rustc diagnostics
//! into records addressed by definition and statement.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::index::{display_ns, Graph};
use crate::util::collapse_ws;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diag {
    pub def: String,
    pub stmt: u32,
    pub code: String,
    pub slug: String,
    pub level: String,
    pub expr: String,
    pub why: String,
    pub help: Vec<String>,
    /// true when the position is outside every definition (`def` then holds the namespace)
    pub file_level: bool,
}

impl Diag {
    pub fn is_error(&self) -> bool {
        self.level == "error"
    }

    pub fn key(&self) -> (String, String, String) {
        (self.def.clone(), self.code.clone(), self.why.clone())
    }

    pub fn render(&self) -> String {
        let mut out = format!(
            "diag {} {} {} {} {}\n",
            self.code,
            self.slug,
            self.level,
            if self.file_level { "ns" } else { "def" },
            self.def
        );
        if self.stmt > 0 {
            out.push_str(&format!("at stmt {} expr {}\n", self.stmt, self.expr));
        } else {
            out.push_str(&format!("at {} expr {}\n", if self.file_level { "item" } else { "signature" }, self.expr));
        }
        out.push_str(&format!("why {}", self.why));
        for h in &self.help {
            out.push_str(&format!("\nhelp {h}"));
        }
        out
    }
}

fn slug_for(code: &str, level: &str) -> &'static str {
    match code {
        "E0004" => "non-exhaustive-match",
        "E0023" | "E0026" | "E0027" => "pattern-mismatch",
        "E0061" | "E0060" | "E0057" => "wrong-arg-count",
        "E0063" => "missing-field",
        "E0106" => "missing-lifetime",
        "E0107" => "wrong-generic-count",
        "E0277" => "trait-unsatisfied",
        "E0282" | "E0283" => "type-annotation-needed",
        "E0308" => "type-mismatch",
        "E0369" => "no-operator",
        "E0382" => "use-after-move",
        "E0384" => "assign-immutable",
        "E0412" => "unknown-type",
        "E0423" | "E0424" | "E0425" | "E0426" => "unknown-name",
        "E0428" => "duplicate-definition",
        "E0432" => "unknown-import",
        "E0433" | "E0434" | "E0435" => "unknown-path",
        "E0499" | "E0502" | "E0505" | "E0506" => "borrow-conflict",
        "E0507" => "move-out-of-borrow",
        "E0515" | "E0597" | "E0716" => "outlives-owner",
        "E0559" | "E0560" | "E0609" | "E0610" => "unknown-field",
        "E0596" => "borrow-immutable-as-mutable",
        "E0599" => "unknown-method",
        "E0603" | "E0616" | "E0624" => "private-item",
        "E0000" => "syntax-or-other",
        _ if level == "warning" => "lint",
        _ => "rustc",
    }
}

/// The cargo command: `ARGOT_CARGO` (split on whitespace) or `cargo`.
pub fn cargo_command() -> Vec<String> {
    let raw = std::env::var("ARGOT_CARGO").unwrap_or_default();
    let parts: Vec<String> = raw.split_whitespace().map(|s| s.to_string()).collect();
    if parts.is_empty() { vec!["cargo".to_string()] } else { parts }
}

/// Makes `shadow` hold exactly `files` (plus cargo's own target/ and Cargo.lock), touching only
/// files whose content differs so cargo's incremental state stays valid.
pub fn sync_shadow(shadow: &Path, files: &BTreeMap<String, Vec<u8>>) -> std::io::Result<()> {
    fs::create_dir_all(shadow)?;
    let existing = crate::index::read_workspace(shadow);
    for (rel, bytes) in files {
        if existing.get(rel) != Some(bytes) {
            let path = shadow.join(rel);
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(path, bytes)?;
        }
    }
    for rel in existing.keys() {
        if !files.contains_key(rel) && !rel.ends_with("Cargo.lock") {
            let _ = fs::remove_file(shadow.join(rel));
        }
    }
    Ok(())
}

pub enum CheckResult {
    Ran(Vec<Diag>),
    /// cargo could not be started or produced no usable output
    Unavailable(String),
}

/// Runs cargo check in `shadow` and maps diagnostics onto `graph` (which must describe the
/// same sources as the shadow directory).
pub fn run_check(shadow: &Path, graph: &Graph) -> CheckResult {
    let cmd = cargo_command();
    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .args(["check", "--all-targets", "--message-format=json"])
        .current_dir(shadow)
        .env_remove("CARGO_TARGET_DIR")
        .output();
    let output = match output {
        Ok(o) => o,
        Err(e) => return CheckResult::Unavailable(format!("cannot run {}: {e}", cmd.join(" "))),
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut diags: Vec<Diag> = Vec::new();
    let mut saw_json = false;
    for line in stdout.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        saw_json = true;
        if value["reason"] != "compiler-message" {
            continue;
        }
        if let Some(d) = translate(&value["message"], graph) {
            if !diags.contains(&d) {
                diags.push(d);
            }
        }
    }
    if !output.status.success() && !diags.iter().any(|d| d.is_error()) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).rev().take(3).collect();
        let why = collapse_ws(&tail.into_iter().rev().collect::<Vec<_>>().join(" | "));
        if !saw_json {
            return CheckResult::Unavailable(format!("{} check failed: {why}", cmd.join(" ")));
        }
        diags.push(Diag {
            def: "(workspace)".into(),
            stmt: 0,
            code: "C0001".into(),
            slug: "cargo-failed".into(),
            level: "error".into(),
            expr: "-".into(),
            why,
            help: Vec::new(),
            file_level: true,
        });
    }
    diags.sort();
    CheckResult::Ran(diags)
}

fn translate(msg: &serde_json::Value, graph: &Graph) -> Option<Diag> {
    let level = msg["level"].as_str()?;
    if level != "error" && level != "warning" {
        return None;
    }
    let text = msg["message"].as_str().unwrap_or("");
    let spans = msg["spans"].as_array()?;
    let span = spans.iter().find(|s| s["is_primary"] == true).or_else(|| spans.first())?;
    let file = span["file_name"].as_str()?.replace('\\', "/");
    let start = span["byte_start"].as_u64()? as usize;
    let end = span["byte_end"].as_u64()? as usize;
    let code = msg["code"]["code"].as_str().unwrap_or("E0000").to_string();
    let label = span["label"].as_str().unwrap_or("");
    let mut why = text.to_string();
    if !label.is_empty() && label != text {
        why.push_str(": ");
        why.push_str(label);
    }
    let src = graph.files.get(&file);
    let mut expr = src
        .and_then(|s| s.get(start..end.min(s.len())))
        .map(collapse_ws)
        .unwrap_or_default();
    if expr.len() > 100 {
        let mut cut = 97;
        while !expr.is_char_boundary(cut) {
            cut -= 1;
        }
        expr.truncate(cut);
        expr.push_str("...");
    }
    if expr.is_empty() {
        expr = "-".into();
    }
    let mut help = Vec::new();
    if let Some(children) = msg["children"].as_array() {
        for c in children {
            let lvl = c["level"].as_str().unwrap_or("");
            if (lvl == "help" || lvl == "note") && help.len() < 2 {
                let mut h = c["message"].as_str().unwrap_or("").to_string();
                if h.starts_with("`#[warn(") || h.starts_with("`#[deny(") || h.starts_with("for more information") {
                    continue;
                }
                if let Some(rep) = c["spans"].as_array().and_then(|s| s.first()).and_then(|s| s["suggested_replacement"].as_str()) {
                    if !rep.is_empty() {
                        h.push_str(&format!(": `{}`", collapse_ws(rep)));
                    }
                }
                help.push(collapse_ws(&h));
            }
        }
    }
    let (def, stmt, file_level) = match graph.def_at(&file, start) {
        Some(i) => {
            let d = &graph.defs[i];
            let stmt = d
                .raw
                .stmts
                .iter()
                .position(|(s, e)| start >= *s && start < *e)
                .map(|p| p as u32 + 1)
                .unwrap_or(0);
            (d.name.clone(), stmt, false)
        }
        None => (display_ns(&graph.ns_at(&file, start)).to_string(), 0, true),
    };
    Some(Diag {
        def,
        stmt,
        slug: slug_for(&code, level).to_string(),
        code,
        level: level.to_string(),
        expr,
        why: collapse_ws(&why),
        help,
        file_level,
    })
}

/// Per-workspace state kept outside the workspace so that the control arms see no extra files.
pub struct State {
    pub dir: PathBuf,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Checkpoint {
    pub fingerprint: String,
    /// name -> (interface hash, body hash)
    pub defs: BTreeMap<String, (String, String)>,
}

impl State {
    pub fn new(ws: &Path, explicit: Option<&str>) -> State {
        let dir = match explicit {
            Some(d) => PathBuf::from(d),
            None => {
                let canon = fs::canonicalize(ws).unwrap_or_else(|_| ws.to_path_buf());
                let id = crate::util::sha_hex(canon.to_string_lossy().as_bytes());
                std::env::temp_dir().join("argot-graph").join(&id[..16])
            }
        };
        let _ = fs::create_dir_all(&dir);
        State { dir }
    }

    pub fn cache_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    pub fn shadow(&self) -> PathBuf {
        self.dir.join("shadow")
    }

    pub fn cached_diags(&self, fingerprint: &str) -> Option<Vec<Diag>> {
        let bytes = fs::read(self.dir.join("diags").join(format!("{fingerprint}.json"))).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn store_diags(&self, fingerprint: &str, diags: &[Diag]) {
        let dir = self.dir.join("diags");
        let _ = fs::create_dir_all(&dir);
        if let Ok(bytes) = serde_json::to_vec(diags) {
            let _ = fs::write(dir.join(format!("{fingerprint}.json")), bytes);
        }
    }

    pub fn checkpoint(&self) -> Option<Checkpoint> {
        let bytes = fs::read(self.dir.join("checkpoint.json")).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn set_checkpoint(&self, graph: &Graph) {
        let cp = Checkpoint {
            fingerprint: graph.fingerprint.clone(),
            defs: graph
                .defs
                .iter()
                .map(|d| (d.name.clone(), (d.raw.iface_hash.clone(), d.raw.body_hash.clone())))
                .collect(),
        };
        if let Ok(bytes) = serde_json::to_vec(&cp) {
            let _ = fs::write(self.dir.join("checkpoint.json"), bytes);
        }
    }

    fn seen_path(&self, session: &str) -> PathBuf {
        let safe = session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !session.is_empty();
        let id = if safe { session.to_string() } else { crate::util::sha_hex(session.as_bytes())[..16].to_string() };
        self.dir.join(format!("seen-{id}.json"))
    }

    /// The session's read set: definition name -> interface hash it was last shown with.
    pub fn seen(&self, session: &str) -> BTreeMap<String, String> {
        fs::read(self.seen_path(session))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn mark_seen(&self, session: &str, entries: &[(String, String)]) {
        if entries.is_empty() {
            return;
        }
        let path = self.seen_path(session);
        // short exclusive section so that concurrent queries of one session do not lose marks
        let lock = path.with_extension("lock");
        let mut held = false;
        for _ in 0..200 {
            if fs::OpenOptions::new().write(true).create_new(true).open(&lock).is_ok() {
                held = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut seen = self.seen(session);
        for (name, hash) in entries {
            seen.insert(name.clone(), hash.clone());
        }
        if let Ok(bytes) = serde_json::to_vec(&seen) {
            let tmp = path.with_extension(format!("tmp{}", std::process::id()));
            if fs::write(&tmp, bytes).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
        if held {
            let _ = fs::remove_file(&lock);
        }
    }

    pub fn next_commit(&self) -> u64 {
        let path = self.dir.join("commit");
        let n = fs::read_to_string(&path).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0) + 1;
        let _ = fs::write(path, n.to_string());
        n
    }

    /// Exclusive lock for the validate-and-write step of a commit and for shadow use.
    pub fn lock(&self) -> Option<Lock> {
        let path = self.dir.join("lock");
        for _ in 0..600 {
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Some(Lock { path }),
                Err(_) => {
                    // a lock older than 10 minutes is stale
                    if let Ok(meta) = fs::metadata(&path) {
                        if meta.modified().ok().and_then(|m| m.elapsed().ok()).map_or(false, |e| e.as_secs() > 600) {
                            let _ = fs::remove_file(&path);
                            continue;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
        None
    }
}

pub struct Lock {
    path: PathBuf,
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
