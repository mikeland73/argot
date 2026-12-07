//! argot-graph: P3 Phase 0. A query/patch protocol over a plain Rust cargo workspace.

mod check;
mod index;
mod parse;
mod patch;
mod query;
mod util;

use std::io::Read;
use std::path::PathBuf;

use check::State;
use index::Graph;
use patch::{Op, Patch};
use query::{split_words, Ctx};
use util::Framer;

struct Config {
    ws: PathBuf,
    state: State,
    read_only: bool,
    allow_broken: bool,
    session: String,
}

fn usage() -> &'static str {
    "usage: argot-graph [--ws DIR] [--session ID] [--read-only] [--allow-broken] [--state DIR] [RECORD]\n\
     RECORD is one protocol record, e.g.  q index budget 1500   or   q slice pricing.order_total depth 2\n\
     `patch` and `dryrun` read their operations from stdin, ending at `commit`.\n\
     With no RECORD, records are read from stdin. See SPEC.md.\n"
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut ws = std::env::var("ARGOT_WS").ok().map(PathBuf::from);
    let mut state_dir = std::env::var("ARGOT_STATE_DIR").ok();
    let mut read_only = std::env::var("ARGOT_READONLY").map_or(false, |v| v == "1" || v == "true");
    let mut allow_broken = false;
    let mut session = std::env::var("ARGOT_SESSION").unwrap_or_else(|_| "default".to_string());
    let mut record: Vec<String> = Vec::new();
    while !args.is_empty() {
        let a = args.remove(0);
        match a.as_str() {
            "--ws" if !args.is_empty() => ws = Some(PathBuf::from(args.remove(0))),
            "--state" if !args.is_empty() => state_dir = Some(args.remove(0)),
            "--session" if !args.is_empty() => session = args.remove(0),
            "--read-only" => read_only = true,
            "--allow-broken" => allow_broken = true,
            "--help" | "-h" => {
                print!("{}", usage());
                return;
            }
            _ => {
                record.push(a);
                record.append(&mut args);
            }
        }
    }
    let ws = ws.unwrap_or_else(|| PathBuf::from("."));
    if !ws.is_dir() {
        println!("err W404 no-workspace {} is not a directory", ws.display());
        std::process::exit(2);
    }
    if record.first().map(|s| s.as_str()) == Some("dump-tree") && record.len() == 2 {
        // development aid: print the tree-sitter s-expression of a file
        let src = std::fs::read_to_string(&record[1]).unwrap_or_default();
        println!("{}", parse::dump(&src));
        return;
    }
    let state = State::new(&ws, state_dir.as_deref());
    let cfg = Config { ws, state, read_only, allow_broken, session };

    let mut stdin_text = String::new();
    let first = record.first().cloned().unwrap_or_default();
    let needs_stdin = record.is_empty() || first == "patch" || first == "dryrun";
    if needs_stdin {
        let _ = std::io::stdin().read_to_string(&mut stdin_text);
    }
    let mut input = String::new();
    if !record.is_empty() {
        let line: Vec<String> = record
            .iter()
            .map(|w| if w.is_empty() || w.contains(char::is_whitespace) { format!("\"{}\"", w.replace('"', "\\\"")) } else { w.clone() })
            .collect();
        // the block header may be given on the command line or as the first line of stdin
        let stdin_first = stdin_text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        let stdin_has_header = stdin_first.split_whitespace().next().map_or(false, |w| w == "patch" || w == "dryrun");
        if !(needs_stdin && stdin_has_header) {
            input.push_str(&line.join(" "));
            input.push('\n');
        } else if first == "dryrun" && stdin_first.starts_with("patch") {
            // `argot-graph dryrun < patch-file` dry-runs a patch written for commit
            stdin_text = stdin_text.replacen("patch", "dryrun", 1);
        }
    }
    input.push_str(&stdin_text);

    let (output, ok) = run_stream(&cfg, &input);
    print!("{output}");
    std::process::exit(if ok { 0 } else { 1 });
}

fn load(cfg: &Config) -> Graph {
    let g = Graph::load(&cfg.ws, &cfg.state.cache_path());
    if cfg.state.checkpoint().is_none() {
        cfg.state.set_checkpoint(&g);
    }
    if std::env::var("ARGOT_VERBOSE").is_ok() && !g.reparsed.is_empty() {
        eprintln!("note index refreshed {}", g.reparsed.join(" "));
    }
    g
}

fn run_stream(cfg: &Config, input: &str) -> (String, bool) {
    let lines: Vec<&str> = input.lines().collect();
    let mut out = String::new();
    let mut ok = true;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        i += 1;
        if line.is_empty() {
            continue;
        }
        let words = split_words(line);
        match words[0].as_str() {
            "q" if words.get(1).map(|s| s.as_str()) == Some("check") => {
                let _ = load(cfg);
                let budget = words
                    .iter()
                    .position(|w| w == "budget")
                    .and_then(|p| words.get(p + 1))
                    .and_then(|b| b.parse().ok())
                    .unwrap_or(query::DEFAULT_BUDGET);
                let (text, good) = patch::run_check_query(&cfg.ws, &cfg.state, budget);
                out.push_str(&text);
                ok &= good;
            }
            "q" => {
                let g = load(cfg);
                let ctx = Ctx::new(&g, cfg.read_only);
                let (text, good) = ctx.run(line);
                // record what this session was shown: the read set later patches are held to
                let shown: Vec<(String, String)> = ctx
                    .seen
                    .borrow()
                    .iter()
                    .map(|i| (g.defs[*i].name.clone(), g.defs[*i].raw.iface_hash.clone()))
                    .collect();
                cfg.state.mark_seen(&cfg.session, &shown);
                out.push_str(&text);
                ok &= good;
            }
            "checkpoint" => {
                let g = Graph::load(&cfg.ws, &cfg.state.cache_path());
                cfg.state.set_checkpoint(&g);
                out.push_str(&format!("ok checkpoint defs {}\n", g.defs.len()));
            }
            "patch" | "dryrun" => {
                let dryrun = words[0] == "dryrun";
                let allow_broken = cfg.allow_broken || words.iter().any(|w| w == "--allow-broken" || w == "allow-broken");
                let (ops, next, err) = parse_block(&lines, i);
                i = next;
                if let Some(e) = err {
                    out.push_str(&format!("{e}\nrejected P400; nothing written\n"));
                    ok = false;
                    continue;
                }
                if cfg.read_only {
                    out.push_str("err P403 read-only this session is the files arm: edit files with ordinary tools; q commands stay available\n");
                    ok = false;
                    continue;
                }
                let _ = load(cfg);
                let (text, good) = patch::run_patch(&cfg.ws, &cfg.state, &cfg.session, &Patch { ops, dryrun, allow_broken });
                out.push_str(&text);
                ok &= good;
            }
            other => {
                out.push_str(&format!("err Q400 bad-record unknown record kind {other}; expected q, patch, dryrun or checkpoint\n"));
                ok = false;
            }
        }
    }
    (out, ok)
}

/// Parses the operations of a patch block starting at `lines[i]`, up to `commit`.
fn parse_block(lines: &[&str], mut i: usize) -> (Vec<Op>, usize, Option<String>) {
    let mut ops = Vec::new();
    loop {
        if i >= lines.len() {
            return (ops, i, Some("err P400 missing-commit the patch did not end with a commit line (truncated?)".into()));
        }
        let line = lines[i].trim();
        i += 1;
        if line.is_empty() {
            continue;
        }
        let words = split_words(line);
        match words[0].as_str() {
            "commit" | "end" => return (ops, i, None),
            "rename" if words.len() == 3 => ops.push(Op::Rename { old: words[1].clone(), new: words[2].clone() }),
            "del" | "read" | "set" if words.len() >= 3 && words[2].starts_with('@') => {
                let name = words[1].clone();
                let guard = words[2][1..].to_string();
                match words[0].as_str() {
                    "del" => ops.push(Op::Del { name, guard }),
                    "read" => ops.push(Op::Read { name, guard }),
                    _ => {
                        let mut framer = Framer::default();
                        let mut text = String::new();
                        let mut done = false;
                        // code may start on the header line, after the guard
                        if let Some(pos) = line.find(&words[2]) {
                            let rest = line[pos + words[2].len()..].trim();
                            if !rest.is_empty() {
                                text.push_str(rest);
                                text.push('\n');
                                done = framer.feed(rest);
                            }
                        }
                        while !done {
                            if i >= lines.len() {
                                return (ops, i, Some(format!(
                                    "err P400 unbalanced-code set {name}: the definition text never closed its braces"
                                )));
                            }
                            text.push_str(lines[i]);
                            text.push('\n');
                            done = framer.feed(lines[i]);
                            i += 1;
                        }
                        ops.push(Op::Set { name, guard, text });
                    }
                }
            }
            _ => {
                // skip to the end of the block so the rest of the stream is not misread
                let mut j = i;
                while j < lines.len() && !matches!(lines[j].trim(), "commit" | "end") {
                    j += 1;
                }
                return (ops, (j + 1).min(lines.len()), Some(format!(
                    "err P400 bad-op `{line}`; expected: set <def> @<guard> + code, del <def> @<guard>, rename <old> <new>, read <def> @<iface-guard>, commit"
                )));
            }
        }
    }
}
