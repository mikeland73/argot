//! The agent-facing CLI: runs the driver on one source file and renders
//! line-oriented text records (never JSON-wrapped code), in a deterministic order.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::allow;
use crate::lex;

const USAGE: &str = "usage:
  argot-rs check <crate dir | file.rs>
  argot-rs view  <crate dir | file.rs> --sigs [--prefix P]
  argot-rs query <crate dir | file.rs> effects <fn>
  argot-rs query <crate dir | file.rs> flows --from <Type.field>
  argot-rs query <crate dir | file.rs> parsers
  argot-rs put   <crate dir | file.rs> <Def>@<hash>      (new definition text on stdin)
  argot-rs std   [filter]                               (the queryable std allowlist)
  argot-rs run   <crate dir | file.rs>                  (check, then build and execute; exit 3 = refused)
  argot-rs test  <crate dir | file.rs>                  (check, then build and run the #[test] functions)";

// ------------------------------------------------------------ tiny JSON reader

#[derive(Debug, Clone)]
enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    fn get(&self, k: &str) -> &J {
        if let J::Obj(v) = self {
            for (kk, vv) in v {
                if kk == k {
                    return vv;
                }
            }
        }
        &J::Null
    }
    fn str(&self) -> &str {
        if let J::Str(s) = self { s } else { "" }
    }
    fn num(&self) -> usize {
        if let J::Num(n) = self { *n as usize } else { 0 }
    }
    fn arr(&self) -> &[J] {
        if let J::Arr(v) = self { v } else { &[] }
    }
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && (self.b[self.i] as char).is_whitespace() {
            self.i += 1;
        }
    }
    fn value(&mut self) -> Option<J> {
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if *self.b.get(self.i)? == b'}' {
                        self.i += 1;
                        break;
                    }
                    let J::Str(k) = self.value()? else { return None };
                    self.ws();
                    if *self.b.get(self.i)? != b':' {
                        return None;
                    }
                    self.i += 1;
                    let val = self.value()?;
                    v.push((k, val));
                    self.ws();
                    if *self.b.get(self.i)? == b',' {
                        self.i += 1;
                    }
                }
                Some(J::Obj(v))
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if *self.b.get(self.i)? == b']' {
                        self.i += 1;
                        break;
                    }
                    v.push(self.value()?);
                    self.ws();
                    if *self.b.get(self.i)? == b',' {
                        self.i += 1;
                    }
                }
                Some(J::Arr(v))
            }
            b'"' => {
                self.i += 1;
                let mut out: Vec<u8> = Vec::new();
                loop {
                    let c = *self.b.get(self.i)?;
                    self.i += 1;
                    match c {
                        b'"' => break,
                        b'\\' => {
                            let e = *self.b.get(self.i)?;
                            self.i += 1;
                            match e {
                                b'n' => out.push(b'\n'),
                                b't' => out.push(b'\t'),
                                b'r' => out.push(b'\r'),
                                b'u' => {
                                    let hex = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                                    self.i += 4;
                                    let cp = u32::from_str_radix(hex, 16).ok()?;
                                    let ch = char::from_u32(cp).unwrap_or('?');
                                    let mut buf = [0u8; 4];
                                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                                }
                                other => out.push(other),
                            }
                        }
                        other => out.push(other),
                    }
                }
                Some(J::Str(String::from_utf8_lossy(&out).into_owned()))
            }
            b't' => {
                self.i += 4;
                Some(J::Bool(true))
            }
            b'f' => {
                self.i += 5;
                Some(J::Bool(false))
            }
            b'n' => {
                self.i += 4;
                Some(J::Null)
            }
            _ => {
                let s = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok().map(J::Num)
            }
        }
    }
}

fn parse_json(s: &str) -> Option<J> {
    P { b: s.as_bytes(), i: 0 }.value()
}

// -------------------------------------------------------------------- running

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Clone, Debug)]
struct Def {
    name: String,
    hash: String,
    kind: String,
    lo: usize,
    hi: usize,
    line: usize,
    end_line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Diag {
    line: usize,
    col: usize,
    code: String,
    rule: String,
    hint: String,
    rustc: String,
}

#[derive(Clone, Debug)]
struct FnFact {
    name: String,
    sig: String,
    effects: String,
    traps: String,
    latent: String,
    flags: String,
}

#[derive(Default)]
struct Report {
    src_path: PathBuf,
    src: String,
    defs: Vec<Def>,
    diags: Vec<Diag>,
    fns: Vec<FnFact>,
    declassify: Vec<(String, usize, usize)>,
    mints: Vec<(String, usize, usize)>,
    holders: Vec<(String, String)>,
    secrets: Vec<(String, String)>,
    parse_sites: Vec<(String, usize, usize)>,
    typed_ok: bool,
    analysis_ok: bool,
    internal: Option<String>,
}

impl Report {
    fn accepted(&self) -> bool {
        self.diags.is_empty() && self.typed_ok && self.analysis_ok && self.internal.is_none()
    }

    /// Innermost definition containing a line.
    fn def_at(&self, line: usize) -> Option<&Def> {
        self.defs.iter().filter(|d| d.line <= line && line <= d.end_line).min_by_key(|d| d.end_line - d.line)
    }

    fn def_named(&self, name: &str) -> Option<&Def> {
        self.defs.iter().find(|d| d.name == name)
    }

    fn site(&self, line: usize, col: usize) -> String {
        match self.def_at(line) {
            Some(d) => format!("{}@{} {}:{}", d.name, d.hash, line - d.line + 1, col),
            None => format!("-@- {}:{}", line, col),
        }
    }
}

fn workspace_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// Build argot_std with the pinned nightly and return (rlib, directory of the macro dylib).
fn locate_std() -> Result<(String, String), String> {
    let out = Command::new("cargo")
        .args(["+nightly", "build", "-q", "-p", "argot_std", "--message-format=json", "--manifest-path"])
        .arg(workspace_dir().join("Cargo.toml"))
        .output()
        .map_err(|e| format!("cannot run cargo: {}", e))?;
    if !out.status.success() {
        return Err(format!("building argot_std failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }
    let mut rlib = None;
    let mut deps = None;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some(j) = parse_json(line) else { continue };
        if j.get("reason").str() != "compiler-artifact" {
            continue;
        }
        let name = j.get("target").get("name").str().to_string();
        for f in j.get("filenames").arr() {
            let f = f.str();
            if name == "argot_std" && f.ends_with(".rmeta") {
                rlib = Some(f.to_string());
            }
            if name == "argot_macros" && (f.ends_with(".dylib") || f.ends_with(".so") || f.ends_with(".dll")) {
                deps = Path::new(f).parent().map(|p| p.to_string_lossy().into_owned());
            }
        }
    }
    match (rlib, deps) {
        (Some(r), Some(d)) => Ok((r, d)),
        _ => Err("could not locate the argot_std artifacts in cargo's output".to_string()),
    }
}

fn resolve_source(target: &str) -> Result<PathBuf, String> {
    let p = Path::new(target);
    if p.is_dir() {
        for cand in ["src/main.rs", "src/lib.rs"] {
            if p.join(cand).is_file() {
                return Ok(p.join(cand));
            }
        }
        return Err(format!("{}: no src/main.rs or src/lib.rs", target));
    }
    if p.is_file() {
        return Ok(p.to_path_buf());
    }
    Err(format!("{}: no such file or directory", target))
}

fn has_main(src: &str) -> bool {
    let toks = lex::significant_tokens(src);
    let mut depth = 0i32;
    for i in 0..toks.len() {
        match toks[i].1 {
            "{" => depth += 1,
            "}" => depth -= 1,
            "fn" if depth == 0 && toks.get(i + 1).map(|t| t.1) == Some("main") => return true,
            _ => {}
        }
    }
    false
}

fn all_strings(j: &J, out: &mut String) {
    out.push_str(j.get("message").str());
    out.push('\n');
    for s in j.get("spans").arr() {
        out.push_str(s.get("label").str());
        out.push('\n');
        for t in s.get("text").arr() {
            out.push_str(t.get("text").str());
            out.push('\n');
        }
    }
    for c in j.get("children").arr() {
        all_strings(c, out);
    }
}

/// Rewrite one rustc error as an Argot record. rustc's own help lines often
/// point outside the subset ("add a lifetime", "use Arc"), so they are dropped
/// and replaced by the Argot rewrite.
fn map_rustc(j: &J) -> (String, String, String) {
    let code = j.get("code").get("code").str().to_string();
    let msg = j.get("message").str().to_string();
    let mut all = String::new();
    all_strings(j, &mut all);
    let has = |s: &str| all.contains(s);
    if has("cannot be shared between threads safely") || has("cannot be sent between threads safely") {
        return (
            "CONC004".into(),
            "a par_map task may capture only data and read-only capabilities (DirRead, TableRead); write and nondeterministic capabilities are not Sync (rule 5)".into(),
            "attenuate before the par_map (`let ro = dir.read_only();`) and capture `&ro`; do sends, writes, console output, clock reads and the choice of exit status in the parent, before or after par_map".into(),
        );
    }
    if has("par_map") && matches!(code.as_str(), "E0594" | "E0596" | "E0525" | "E0499" | "E0502" | "E0506" | "E0373" | "E0507") {
        return (
            "CONC002".into(),
            "a par_map task may not mutate or consume captured state; tasks return values, the parent merges (rule 5)".into(),
            "return the value from the closure and fold the returned Vec in the parent".into(),
        );
    }
    if has("fn pointer") && has("closure") {
        if has("Untrusted") || has(".parse(") {
            return (
                "SEC004".into(),
                "`Untrusted::parse` takes a `#[parser]` function pointer; a capturing closure is not one (rule 4)".into(),
                "write a top-level `#[parser] fn name(b: &[u8]) -> Option<T>` and pass its name".into(),
            );
        }
        return (
            "SEC001".into(),
            "label eliminators take a non-capturing function pointer; a capturing closure could copy the secret out (rule 4)".into(),
            "write a top-level trap-free `fn name(x: &T) -> U` and pass its name; the result stays a Secret".into(),
        );
    }
    let sealed_codes = matches!(code.as_str(), "E0277" | "E0369" | "E0599" | "E0616" | "E0608" | "E0614" | "E0609" | "E0610" | "E0600" | "E0604" | "E0605" | "E0606");
    if code == "E0308" && has("Declass<") {
        return (
            "SEC003".into(),
            "`Declass<P>` declassifies only `Secret<_, P>` of the same policy P (rule 4)".into(),
            "obtain the token for this policy from main: `root.declass::<P>()`, passed down as `&Declass<P>`".into(),
        );
    }
    if has("Secret<") && sealed_codes {
        return (
            "SEC002".into(),
            "`Secret` is sealed: no Display, Debug, Eq, field or accessor; its eliminators are map(fn) and declassify(&Declass<P>) (rule 4)".into(),
            "keep the value inside the Secret with `.map(named_fn)`, or declassify with a `&Declass<P>` passed down from main".into(),
        );
    }
    if has("Untrusted<") && sealed_codes {
        return (
            "SEC005".into(),
            "`Untrusted` is sealed; its only eliminator is `.parse(parser_fn)` with a `#[parser]` function (rule 4)".into(),
            "write a `#[parser] fn` and call raw.parse(that_fn)".into(),
        );
    }
    if matches!(code.as_str(), "E0451" | "E0423" | "E0603" | "E0616" | "E0639")
        && ["Declass", "Root", "Dir", "Net", "Clock", "Console", "Exit", "Status", "Table", "Secret", "Untrusted"].iter().any(|n| has(n))
    {
        return (
            "CAP002".into(),
            "capability and label types cannot be constructed or opened; they come only from `root()` in main (rule 3)".into(),
            "take the capability as a parameter".into(),
        );
    }
    let label = j.get("spans").arr().iter().find(|s| matches!(s.get("is_primary"), J::Bool(true))).map(|s| s.get("label").str().to_string()).unwrap_or_default();
    let rule = if label.is_empty() { format!("rustc: {}", msg) } else { format!("rustc: {} ({})", msg, label) };
    // Argot rewrites for the rustc errors whose own suggestions leave the subset.
    let hint = match code.as_str() {
        "E0106" | "E0621" | "E0623" | "E0495" => {
            "lifetimes cannot be written in Argot: return an owned value (String, Vec, a clone), or take exactly one reference parameter so elision applies"
        }
        "E0515" | "E0597" | "E0716" | "E0503" => "return or store an owned value instead of a reference to a local",
        "E0382" => "clone before the move, or pass a reference; do not reach for Rc/Arc (removed)",
        "E0499" | "E0502" | "E0505" | "E0506" => {
            "finish the first borrow before starting the second: copy the needed value out, or use std::mem::take / indices; RefCell and Mutex are removed"
        }
        _ => "",
    };
    // A deny-by-default rustc lint (its "code" is the lint's name, not E0000).
    if !code.is_empty() && !(code.starts_with('E') && code[1..].chars().all(|c| c.is_ascii_digit())) {
        return (
            "LINT001".into(),
            format!("rustc refuses to build this ({}): {}", code, rule.trim_start_matches("rustc: ").replace('\n', " ")),
            "the operation always traps on these constants; fix the arithmetic or the index".into(),
        );
    }
    (if code.is_empty() { "RUSTC".to_string() } else { code }, rule.replace('\n', " "), hint.to_string())
}

fn analyze(target: &str) -> Result<Report, String> {
    analyze_as(target, false)
}

/// `test`: analyse the configuration that `argot-rs test` builds (`--test`), in
/// which the `#[cfg(test)]` items and `#[test]` functions exist.
fn analyze_as(target: &str, test: bool) -> Result<Report, String> {
    let src_path = resolve_source(target)?;
    let src = std::fs::read_to_string(&src_path).map_err(|e| format!("{}: {}", src_path.display(), e))?;
    let (rlib, deps) = locate_std()?;
    let tmp = std::env::temp_dir().join(format!("argot-rs-{}-{}.facts", std::process::id(), typed_hash(&src_path.to_string_lossy())));
    let _ = std::fs::remove_file(&tmp);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let crate_type = if test {
        "test"
    } else if has_main(&src) {
        "bin"
    } else {
        "lib"
    };
    let out = Command::new(exe)
        .arg("__driver")
        .arg(&src_path)
        .arg(&tmp)
        .arg(crate_type)
        .arg(&rlib)
        .arg(&deps)
        .output()
        .map_err(|e| format!("cannot run the driver: {}", e))?;
    let facts = std::fs::read_to_string(&tmp).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);

    let mut r = Report { src_path, src, ..Report::default() };
    for line in facts.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let n = |i: usize| f.get(i).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        let s = |i: usize| f.get(i).map(|s| unesc(s)).unwrap_or_default();
        match f[0] {
            "DEF" => r.defs.push(Def { name: s(1), hash: s(2), kind: s(3), lo: n(4), hi: n(5), line: n(6), end_line: n(7) }),
            "DIAG" => r.diags.push(Diag { code: s(1), line: n(2), col: n(3), rule: s(4), hint: s(5), rustc: String::new() }),
            "FN" => r.fns.push(FnFact { name: s(1), sig: s(2), effects: s(3), traps: s(4), latent: s(5), flags: s(6) }),
            "DECLASSIFY" => r.declassify.push((s(1), n(2), n(3))),
            "MINT" => r.mints.push((s(1), n(2), n(3))),
            "HOLDER" => r.holders.push((s(1), s(2))),
            "SECRET" => r.secrets.push((s(1), s(2))),
            "PARSESITE" => r.parse_sites.push((s(1), n(2), n(3))),
            "TYPED" => r.typed_ok = true,
            "ANALYSIS" => r.analysis_ok = true,
            _ => {}
        }
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut rustc_errors = 0;
    let mut other: Vec<String> = Vec::new();
    for line in stderr.lines() {
        if !line.starts_with('{') {
            if !line.trim().is_empty() {
                other.push(line.to_string());
            }
            continue;
        }
        let Some(j) = parse_json(line) else { continue };
        if j.get("level").str() != "error" && j.get("level").str() != "error: internal compiler error" {
            continue;
        }
        let Some(primary) = j.get("spans").arr().iter().find(|s| matches!(s.get("is_primary"), J::Bool(true))) else {
            continue;
        };
        rustc_errors += 1;
        let (code, rule, hint) = map_rustc(&j);
        let rustc = format!("{} {}", j.get("code").get("code").str(), j.get("message").str().replace('\n', " ")).trim().to_string();
        r.diags.push(Diag {
            line: primary.get("line_start").num(),
            col: primary.get("column_start").num(),
            rustc: if code.starts_with('E') && code.len() == 5 { String::new() } else { rustc },
            code,
            rule,
            hint,
        });
    }
    r.diags.sort();
    r.diags.dedup();
    if !out.status.success() && rustc_errors == 0 && r.diags.is_empty() {
        r.internal = Some(format!("the driver failed without a diagnostic (exit {:?}): {}", out.status.code(), other.join(" | ")));
    } else if (!r.typed_ok || !r.analysis_ok) && r.diags.is_empty() {
        r.internal = Some(format!("the analysis did not complete: {}", other.join(" | ")));
    }
    Ok(r)
}

fn typed_hash(s: &str) -> String {
    crate::typed::fnv(s)
}

/// Records are sorted by position. Repeats of the same code and rule inside one
/// definition are folded into the first record as an `also:` line, so a banned
/// type used ten times costs one record, not ten.
fn grouped(r: &Report) -> Vec<(&Diag, Vec<&Diag>)> {
    let mut out: Vec<(&Diag, Vec<&Diag>)> = Vec::new();
    for d in &r.diags {
        let def = r.def_at(d.line).map(|x| x.name.clone());
        let found = out.iter_mut().find(|(first, _)| {
            first.code == d.code && first.rule == d.rule && r.def_at(first.line).map(|x| x.name.clone()) == def
        });
        match found {
            Some((_, rest)) => rest.push(d),
            None => out.push((d, Vec::new())),
        }
    }
    out
}

fn render_diags(r: &Report) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = r.src.lines().collect();
    let file = r.src_path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    for (d, rest) in grouped(r) {
        out.push_str(&format!("E {} {}\n", d.code, r.site(d.line, d.col)));
        out.push_str(&format!("at: {}:{}:{}\n", file, d.line, d.col));
        if let Some(l) = lines.get(d.line.wrapping_sub(1)) {
            out.push_str(&format!("have: {}\n", l.trim()));
        }
        out.push_str(&format!("rule: {}\n", d.rule));
        if !d.hint.is_empty() {
            out.push_str(&format!("hint: {}\n", d.hint));
        }
        if !d.rustc.is_empty() {
            out.push_str(&format!("rustc: {}\n", d.rustc));
        }
        if !rest.is_empty() {
            let base = r.def_at(d.line).map(|x| x.line).unwrap_or(1);
            let sites: Vec<String> = rest.iter().map(|x| format!("{}:{}", x.line + 1 - base, x.col)).collect();
            out.push_str(&format!("also: {}\n", sites.join(" ")));
        }
        out.push('\n');
    }
    if let Some(i) = &r.internal {
        out.push_str(&format!("E INTERNAL -@- 0:0\nrule: {} (fail closed)\n\n", i));
    }
    out
}

fn status_line(r: &Report) -> String {
    if r.accepted() {
        format!("check: ACCEPTED {} definitions, {} functions analysed", r.defs.len(), r.fns.len())
    } else {
        let mut codes: Vec<&str> = r.diags.iter().map(|d| d.code.as_str()).collect();
        if r.internal.is_some() {
            codes.push("INTERNAL");
        }
        codes.sort();
        codes.dedup();
        format!("check: REJECTED {} diagnostics [{}]", grouped(r).len() + r.internal.iter().count(), codes.join(" "))
    }
}

fn braces(s: &str) -> String {
    format!("{{{}}}", s.replace(',', ", "))
}

fn or_none(s: &str) -> &str {
    if s.is_empty() { "none" } else { s }
}

fn cmd_check(target: &str) -> Result<ExitCode, String> {
    let r = analyze(target)?;
    print!("{}", render_diags(&r));
    println!("{}", status_line(&r));
    Ok(if r.accepted() { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

/// Views and queries are only meaningful for a program the checker accepts.
fn require_accepted(r: &Report) -> Option<ExitCode> {
    if r.accepted() {
        return None;
    }
    print!("{}", render_diags(r));
    println!("{}", status_line(r));
    println!("note: views and queries need a program that passes `check`");
    Some(ExitCode::from(1))
}

fn cmd_view(target: &str, rest: &[String]) -> Result<ExitCode, String> {
    if !rest.iter().any(|a| a == "--sigs") {
        return Err("view: only `--sigs [--prefix P]` is implemented in this prototype".to_string());
    }
    let prefix = rest.iter().position(|a| a == "--prefix").and_then(|i| rest.get(i + 1)).cloned().unwrap_or_default();
    let r = analyze(target)?;
    if let Some(code) = require_accepted(&r) {
        return Ok(code);
    }
    let fns: BTreeMap<&str, &FnFact> = r.fns.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut defs: Vec<&Def> = r.defs.iter().filter(|d| d.name.starts_with(&prefix)).collect();
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    for d in defs {
        let text = &r.src[d.lo..d.hi];
        println!("D {}@{} {}", d.name, d.hash, d.kind);
        match fns.get(d.name.as_str()) {
            Some(f) => {
                println!("sig: {}", f.sig);
                for (k, e) in lex::contracts_in(text) {
                    if !e.is_empty() {
                        println!("{}: {}", k, e);
                    }
                }
                let latent = if f.latent.is_empty() { String::new() } else { format!(" + latent({})", f.latent) };
                println!("effects: {}{}", braces(&f.effects), latent);
                println!("trap: {}", or_none(&f.traps));
                if !f.flags.is_empty() {
                    println!("attrs: {}", f.flags);
                }
            }
            None => {
                let head = text.lines().find(|l| !l.trim().starts_with("#[") && !l.trim().starts_with("///") && !l.trim().is_empty()).unwrap_or("");
                for (k, e) in lex::contracts_in(text) {
                    if !e.is_empty() {
                        println!("{}: {}", k, e);
                    }
                }
                println!("sig: {}", head.trim().trim_end_matches('{').trim());
            }
        }
        println!();
    }
    println!("note: every function can also exhaust memory or stack (resource exhaustion is not a tracked trap)");
    Ok(ExitCode::SUCCESS)
}

fn cmd_query(target: &str, rest: &[String]) -> Result<ExitCode, String> {
    let r = analyze(target)?;
    if let Some(code) = require_accepted(&r) {
        return Ok(code);
    }
    match rest.first().map(|s| s.as_str()) {
        Some("effects") => {
            let name = rest.get(1).ok_or("query effects <fn>")?;
            let Some(f) = r.fns.iter().find(|f| &f.name == name) else {
                println!("E QUERY001 no function named `{}`", name);
                let mut names: Vec<&str> = r.fns.iter().map(|f| f.name.as_str()).collect();
                names.sort();
                println!("have: {}", names.join(" "));
                return Ok(ExitCode::from(1));
            };
            println!("effects({}) = {}", f.name, braces(&f.effects));
            println!("latent({}) = {}", f.name, or_none(&f.latent));
            println!("trap({}) = {}", f.name, or_none(&f.traps));
        }
        Some("flows") => {
            let from = rest.iter().position(|a| a == "--from").and_then(|i| rest.get(i + 1)).ok_or("query flows --from <Type.field>")?;
            let Some((_, policy)) = r.secrets.iter().find(|(n, _)| n == from) else {
                println!("E QUERY002 `{}` is not a Secret field", from);
                let mut names: Vec<&str> = r.secrets.iter().map(|(n, _)| n.as_str()).collect();
                names.sort();
                println!("have: {}", names.join(" "));
                return Ok(ExitCode::from(1));
            };
            println!("flows --from {}: Secret<_, {}>", from, policy);
            let mut n = 0;
            for (p, l, c) in &r.declassify {
                if p == policy {
                    println!("declassify {}", r.site(*l, *c));
                    n += 1;
                } else if !r.secrets.iter().any(|(_, sp)| sp == p) && !p.chars().next().map_or(false, |c| c.is_uppercase() && p.len() > 1) {
                    // A declassify generic in its policy can release any policy.
                    println!("declassify {} (generic policy {})", r.site(*l, *c), p);
                    n += 1;
                }
            }
            for (p, l, c) in &r.mints {
                if p == policy {
                    println!("mint Declass<{}> {}", policy, r.site(*l, *c));
                }
            }
            for (p, name) in &r.holders {
                if p == policy {
                    println!("holder Declass<{}> {}", policy, name);
                }
            }
            println!("sites: {}", n);
            if n == 0 {
                println!("note: no declassify site for policy {}; by rule 4 the secret has no other way out", policy);
            }
        }
        Some("parsers") => {
            let mut parsers: Vec<&FnFact> = r.fns.iter().filter(|f| f.flags.split(',').any(|x| x == "parser")).collect();
            parsers.sort_by(|a, b| a.name.cmp(&b.name));
            for f in &parsers {
                let hash = r.def_named(&f.name).map(|d| d.hash.clone()).unwrap_or_default();
                println!("parser {}@{}", f.name, hash);
                println!("sig: {}", f.sig);
                println!("trap: {}", or_none(&f.traps));
                for (p, l, c) in &r.parse_sites {
                    if p == &f.name {
                        println!("used: {}", r.site(*l, *c));
                    }
                }
                println!();
            }
            println!("parsers: {}", parsers.len());
        }
        _ => return Err("query: expected `effects <fn>`, `flows --from <Type.field>` or `parsers`".to_string()),
    }
    Ok(ExitCode::SUCCESS)
}

/// `put Def@hash`: replace one definition, addressed by name and guarded by the
/// content hash the caller last saw. A stale hash is rejected and nothing is written.
fn cmd_put(target: &str, rest: &[String]) -> Result<ExitCode, String> {
    let addr = rest.first().ok_or("put <Def>@<hash>")?;
    let (name, hash) = addr.split_once('@').ok_or("put: address must be <Def>@<hash>")?;
    let mut new_text = String::new();
    std::io::stdin().read_to_string(&mut new_text).map_err(|e| e.to_string())?;
    let new_text = new_text.trim_end().to_string();
    if new_text.trim().is_empty() {
        return Err("put: empty definition on stdin".to_string());
    }
    let r = analyze(target)?;
    let Some(d) = r.def_named(name) else {
        println!("E PUT001 no definition named `{}`", name);
        let mut names: Vec<String> = r.defs.iter().map(|d| format!("{}@{}", d.name, d.hash)).collect();
        names.sort();
        println!("have: {}", names.join(" "));
        return Ok(ExitCode::from(1));
    };
    if d.hash != hash {
        println!("E PUT002 stale hash for `{}`: you sent @{}, current is @{}", name, hash, d.hash);
        println!("rule: an edit must be based on the current definition; nothing was written");
        println!("hint: re-read it with `argot-rs view <crate> --sigs --prefix {}` and resend against @{}", name, d.hash);
        return Ok(ExitCode::from(1));
    }
    let mut out = String::new();
    out.push_str(&r.src[..d.lo]);
    out.push_str(&new_text);
    out.push_str(&r.src[d.hi..]);
    std::fs::write(&r.src_path, &out).map_err(|e| e.to_string())?;
    let r2 = analyze(target)?;
    match r2.def_named(name) {
        Some(nd) => println!("put: {}@{} -> {}@{}", name, hash, nd.name, nd.hash),
        None => println!("put: {}@{} written (the definition no longer parses under that name)", name, hash),
    }
    print!("{}", render_diags(&r2));
    println!("{}", status_line(&r2));
    Ok(if r2.accepted() { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

/// `run` / `test`: check first and refuse (exit 3, nothing on stdout) unless the
/// program is accepted; then build this exact source from scratch into a fresh
/// temporary directory and execute it. There is no cached artefact, so what runs
/// is always what was just checked. Traps abort (`-C panic=abort`) and overflow
/// checks are on; the exit status of an aborted run is reported as 134.
/// A program that `check` accepts but rustc then refuses to build is refused
/// with BUILD001 (not expected: `check` runs rustc's deny-by-default MIR lints).
fn cmd_run(target: &str, test: bool) -> Result<ExitCode, String> {
    let r = analyze(target)?;
    if !r.accepted() {
        eprint!("{}", render_diags(&r));
        eprintln!("{}", status_line(&r));
        eprintln!("refused: the program does not pass `check`");
        return Ok(ExitCode::from(3));
    }
    if !test && !has_main(&r.src) {
        // `check` analysed the file as a library, because it has no `fn main`
        // at the top level. Building it as a program would let rustc find an
        // entry point that was never checked as one. Nothing is built.
        eprintln!("E BUILD001 no `fn main` at the top level of the file");
        eprintln!("rule: `run` executes a program; its entry point is the crate-root `fn main`, checked as such");
        eprintln!("refused: the program has no entry point");
        return Ok(ExitCode::from(3));
    }
    if test {
        // The test build contains code the check above never saw: everything
        // under `#[cfg(test)]` and every `#[test]` function. Check that
        // configuration too, with the same rules, before building it.
        let rt = analyze_as(target, true)?;
        if !rt.accepted() {
            eprint!("{}", render_diags(&rt));
            eprintln!("{}", status_line(&rt));
            eprintln!("refused: the test configuration (`#[cfg(test)]` items and `#[test]` functions) does not pass `check`");
            return Ok(ExitCode::from(3));
        }
    }
    let (rmeta, deps) = locate_std()?;
    let rlib = Path::new(&rmeta).with_extension("rlib");
    let dir = std::env::temp_dir().join(format!("argot-rs-run-{}-{}", std::process::id(), typed_hash(&r.src_path.to_string_lossy())));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let exe = dir.join("prog");
    let mut cmd = Command::new(Path::new(env!("ARGOT_SYSROOT")).join("bin").join("rustc"));
    cmd.arg(&r.src_path)
        .args(["--edition=2021", "--crate-name", "argot_program", "--sysroot", env!("ARGOT_SYSROOT")])
        .arg("--extern")
        .arg(format!("argot_std={}", rlib.display()))
        // cargo builds the rlib without embedded metadata; rustc needs the .rmeta too
        .arg("--extern")
        .arg(format!("argot_std={}", rmeta))
        .arg("-L")
        .arg(format!("dependency={}", deps))
        .args(["-Coverflow-checks=on", "-Cdebuginfo=0", "-Awarnings"])
        .arg("-o")
        .arg(&exe);
    if test {
        // libtest needs unwinding to report a failing test and carry on
        cmd.arg("--test");
    } else {
        cmd.arg("-Cpanic=abort");
    }
    let built = cmd.output().map_err(|e| format!("cannot run rustc: {}", e));
    let built = match built {
        Ok(b) => b,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
    };
    if !built.status.success() {
        let err = String::from_utf8_lossy(&built.stderr);
        let first = err.lines().find(|l| l.starts_with("error")).unwrap_or("rustc failed");
        eprintln!("E BUILD001 {}", first);
        eprintln!("rule: a checked program must also build; `check` does not run code generation");
        eprintln!("refused: the program passes `check` but does not build");
        let _ = std::fs::remove_dir_all(&dir);
        return Ok(ExitCode::from(3));
    }
    let mut prog = Command::new(&exe);
    if test {
        // libtest runs each `#[test]` on its own thread by default. Every test
        // may mint a `Root`, and all of them share the process's stdin and
        // stdout: that is concurrency outside `par_map`, with results that
        // depend on the schedule. Run the tests one at a time, in libtest's
        // fixed (name) order, and let nothing in the environment change that.
        prog.arg("--test-threads=1");
        for var in ["RUST_TEST_THREADS", "RUST_TEST_SHUFFLE", "RUST_TEST_SHUFFLE_SEED", "RUST_TEST_NOCAPTURE", "RUST_TEST_TIME_UNIT", "RUST_TEST_TIME_INTEGRATION", "RUST_TEST_TIME_DOCTEST"] {
            prog.env_remove(var);
        }
    }
    let status = prog.status().map_err(|e| format!("cannot execute the program: {}", e));
    let _ = std::fs::remove_dir_all(&dir);
    let status = status?;
    let code = match status.code() {
        Some(c) => c,
        None => {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                128 + status.signal().unwrap_or(0)
            }
            #[cfg(not(unix))]
            {
                134
            }
        }
    };
    Ok(ExitCode::from((code & 0xff) as u8))
}

pub fn main(args: &[String]) -> ExitCode {
    let res = match (args.first().map(|s| s.as_str()), args.get(1)) {
        (Some("check"), Some(t)) => cmd_check(t),
        (Some("view"), Some(t)) => cmd_view(t, &args[2..]),
        (Some("query"), Some(t)) => cmd_query(t, &args[2..]),
        (Some("put"), Some(t)) => cmd_put(t, &args[2..]),
        (Some("run"), Some(t)) => cmd_run(t, false),
        (Some("test"), Some(t)) => cmd_run(t, true),
        (Some("std"), f) => {
            for l in allow::list(f.map(|s| s.as_str()).unwrap_or("")) {
                println!("{}", l);
            }
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(USAGE.to_string()),
    };
    match res {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            ExitCode::from(2)
        }
    }
}
