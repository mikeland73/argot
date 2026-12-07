//! Guarded, atomic patches (`set`, `del`, `rename`, `read`), dry runs and `q check`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::check::{run_check, sync_shadow, CheckResult, Diag, State};
use crate::index::{read_workspace, rust_sources, Cache, Certainty, Graph};
use crate::parse::{dedent_code, indent_code, parse_file, Kind};
use crate::query::unknown_def;
use crate::util::{guard_of, Out};

#[derive(Debug, Clone)]
pub enum Op {
    Set { name: String, guard: String, text: String },
    Del { name: String, guard: String },
    Rename { old: String, new: String },
    Read { name: String, guard: String },
}

pub struct Patch {
    pub ops: Vec<Op>,
    pub dryrun: bool,
    pub allow_broken: bool,
}

struct Applied {
    files: BTreeMap<String, String>,
    /// post-patch names of definitions the patch wrote
    touched: Vec<String>,
    /// (old, new, sites, files)
    renames: Vec<(String, String, usize, usize)>,
    warnings: Vec<String>,
    /// post-patch names of definitions in which a rename rewrote a reference
    rewritten: BTreeSet<String>,
}

/// Method names that std macros call with method syntax; an inherent method of that name
/// would silently take over those calls.
const MACRO_CALLED_METHODS: &[&str] = &["write_fmt", "write_str"];

/// Maps a name valid after the renames seen so far back to its pre-patch name.
fn orig_name(name: &str, renames: &[(String, String)]) -> String {
    let mut name = name.to_string();
    for (old, new) in renames.iter().rev() {
        if name == *new {
            name = old.clone();
        } else if let Some(rest) = name.strip_prefix(&format!("{new}.")) {
            name = format!("{old}.{rest}");
        }
    }
    name
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().map_or(false, |c| c.is_alphabetic() || c == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn kind_class(k: Kind) -> u8 {
    match k {
        Kind::Fn | Kind::Method => 0,
        Kind::Struct => 1,
        Kind::Enum => 2,
        Kind::Const => 3,
        Kind::Static => 4,
        Kind::Trait => 5,
        Kind::Impl => 6,
        Kind::Type => 7,
    }
}

/// Validates every guard against the pre-patch graph. Reports all problems, not just the first.
fn validate_guards(g0: &Graph, ops: &[Op]) -> Vec<String> {
    let mut errs = Vec::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    let mut written: BTreeSet<String> = BTreeSet::new();
    for op in ops {
        match op {
            Op::Set { name, guard, .. } | Op::Del { name, guard } => {
                if !written.insert(name.clone()) {
                    errs.push(format!("err P400 duplicate-target def {name} is written twice in one patch"));
                    continue;
                }
                let orig = orig_name(name, &renames);
                match g0.get(&orig) {
                    Some(i) => {
                        let current = g0.defs[i].raw.guard();
                        if guard == "new" {
                            errs.push(format!("err P409 exists def {name} already exists; replace it with its guard @{current}"));
                        } else if *guard != current {
                            errs.push(format!("err P409 stale-guard def {name} given @{guard} current @{current}; re-read it with q slice {name}"));
                        }
                    }
                    None if guard == "new" && matches!(op, Op::Set { .. }) => {}
                    None => errs.push(unknown_def(name, &g0.lookup(name).err().unwrap_or_default()).replace("Q404", "P404").trim_end().replace('\n', "; ")),
                }
            }
            Op::Read { name, guard } => match g0.get(name) {
                Some(i) => {
                    let current = g0.defs[i].raw.iguard();
                    if *guard != current {
                        let hint = if *guard == g0.defs[i].raw.guard() {
                            " (you gave the definition guard; read takes the iface guard from the facts line)"
                        } else {
                            ""
                        };
                        errs.push(format!("err P412 read-set-changed def {name} interface given @{guard} current @{current}{hint}; re-read it with q card {name}"));
                    }
                }
                None => errs.push(format!("err P404 unknown-def {name}")),
            },
            Op::Rename { old, new } => renames.push((old.clone(), new.clone())),
        }
    }
    errs
}

fn replace_range(src: &str, start: usize, end: usize, with: &str) -> String {
    format!("{}{}{}", &src[..start], with, &src[end..])
}

fn line_indent(src: &str, offset: usize) -> (usize, String) {
    let line_start = src[..offset].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let prefix = &src[line_start..offset];
    if prefix.trim().is_empty() { (line_start, prefix.to_string()) } else { (offset, String::new()) }
}

fn apply(g0: &Graph, ops: &[Op], cache: &mut Cache) -> Result<Applied, Vec<String>> {
    let errs = validate_guards(g0, ops);
    if !errs.is_empty() {
        return Err(errs);
    }
    let mut files: BTreeMap<String, String> = g0.files.clone();
    let mut touched: Vec<String> = Vec::new();
    let mut renames = Vec::new();
    let mut warnings = Vec::new();
    let mut rewritten: BTreeSet<String> = BTreeSet::new();
    for op in ops {
        let g = Graph::build(files.clone(), cache);
        match op {
            Op::Read { .. } => {}
            Op::Del { name, .. } => {
                let i = g.get(name).ok_or_else(|| vec![format!("err P404 unknown-def {name}")])?;
                let d = &g.defs[i];
                let src = &files[&d.file];
                let (start, _) = line_indent(src, d.raw.start);
                let mut end = d.raw.end;
                if src[end..].starts_with('\n') {
                    end += 1;
                }
                if src[end..].starts_with('\n') && (start == 0 || src[..start].ends_with("\n\n")) {
                    end += 1;
                }
                let new_src = replace_range(src, start, end, "");
                files.insert(d.file.clone(), new_src);
            }
            Op::Set { name, guard, text } => {
                let body = dedent_code(text.trim_matches('\n'));
                let parsed = parse_file(&body);
                let tops: Vec<_> = parsed.defs.iter().filter(|d| d.parent.is_none() && d.module.is_empty()).collect();
                if parsed.parse_errors > 0 {
                    return Err(vec![format!("err P422 parse-error def {name} the new text does not parse as Rust")]);
                }
                // exactly one item of any kind: no extra modules, uses or macros riding along
                if tops.len() != 1 || parsed.top_items != 1 {
                    return Err(vec![format!(
                        "err P422 not-one-definition def {name} the new text holds {} top-level items; send exactly one definition per set (no mod, use or macro items)",
                        parsed.top_items
                    )]);
                }
                let top = tops[0];
                if guard == "new" {
                    // namespace = longest module prefix that is a file
                    let parts: Vec<&str> = name.split('.').collect();
                    let mut placed = false;
                    for cut in (0..parts.len()).rev() {
                        let module: Vec<String> = parts[..cut].iter().map(|s| s.to_string()).collect();
                        let local = parts[cut..].join(".");
                        let Some((file, _)) = g.file_mod.iter().find(|(_, m)| **m == module) else { continue };
                        if local == top.local {
                            let src = &files[file];
                            let new_src = format!("{}\n\n{}\n", src.trim_end(), body);
                            files.insert(file.clone(), new_src);
                            placed = true;
                        } else if let Some((type_name, member)) = local.rsplit_once('.') {
                            let impl_name = format!("{}.{type_name}.impl", module.join(".")).trim_start_matches('.').to_string();
                            if let (Some(im), true) = (g.get(&impl_name), top.local == member && top.kind == Kind::Fn) {
                                let d = &g.defs[im];
                                let src = &files[&d.file];
                                let (_, pad) = line_indent(src, d.raw.item_start);
                                let close = d.raw.end - 1;
                                let (close_line, _) = line_indent(src, close);
                                let inner = indent_code(&body, &format!("{pad}    "));
                                let sep = if src[..close_line].trim_end().ends_with('{') { "" } else { "\n" };
                                let new_src = format!("{}{sep}{inner}\n{}", &src[..close_line], &src[close_line..]);
                                files.insert(d.file.clone(), new_src);
                                placed = true;
                            }
                        }
                        break;
                    }
                    if !placed {
                        return Err(vec![format!(
                            "err P404 no-place def {name} @new needs an existing module file (ns.name) or an existing inherent impl (ns.Type.method), and the text must define that name"
                        )]);
                    }
                } else {
                    let i = g.get(name).ok_or_else(|| vec![format!("err P404 unknown-def {name}")])?;
                    let d = &g.defs[i];
                    let same_name = if d.raw.kind == Kind::Impl {
                        // the whole local name must match: `Type.impl` or `Type.impl.Trait`
                        // (without the inline-module prefix and the `#n` duplicate suffix)
                        let mut own = d.raw.local.as_str();
                        if !d.raw.module.is_empty() {
                            own = own.strip_prefix(&format!("{}.", d.raw.module.join("."))).unwrap_or(own);
                        }
                        let own = own.split('#').next().unwrap_or(own);
                        top.kind == Kind::Impl && top.local == own
                    } else {
                        top.ident.as_ref().map(|s| s.text.as_str()) == d.raw.ident.as_ref().map(|s| s.text.as_str())
                    };
                    if kind_class(top.kind) != kind_class(d.raw.kind) || !same_name {
                        return Err(vec![format!(
                            "err P422 name-mismatch def {name} is a {} but the new text defines {} {}; use rename to change a name",
                            d.raw.kind.word(),
                            top.kind.word(),
                            top.local
                        )]);
                    }
                    let src = &files[&d.file];
                    let (_, pad) = line_indent(src, d.raw.start);
                    let new_text = indent_code(&body, &pad);
                    let new_src = replace_range(src, d.raw.start, d.raw.end, new_text.trim_start());
                    files.insert(d.file.clone(), new_src);
                }
                touched.push(name.clone());
            }
            Op::Rename { old, new } => {
                let i = g.get(old).ok_or_else(|| {
                    vec![unknown_def(old, &g.lookup(old).err().unwrap_or_default()).replace("Q404", "P404").trim_end().replace('\n', "; ")]
                })?;
                let d = &g.defs[i];
                let (old_prefix, old_ident) = old.rsplit_once('.').unwrap_or(("", old));
                let (new_prefix, new_ident) = new.rsplit_once('.').unwrap_or(("", new));
                if old_prefix != new_prefix {
                    return Err(vec![format!("err P501 unsupported rename {old} {new}: moving between namespaces is not implemented; only the last segment may change")]);
                }
                if !is_ident(new_ident) {
                    return Err(vec![format!("err P422 bad-name rename {old} {new}: {new_ident} is not an identifier")]);
                }
                if g.get(new).is_some() {
                    return Err(vec![format!("err P409 exists rename {old} {new}: {new} already exists")]);
                }
                let trait_bound = d.raw.impl_trait.is_some() || d.parent.map_or(false, |p| g.defs[p].raw.kind == Kind::Trait);
                let Some(ident) = d.raw.ident.clone() else {
                    return Err(vec![format!("err P501 unsupported rename {old}: impl blocks have no name")]);
                };
                if trait_bound || d.raw.kind == Kind::Impl {
                    return Err(vec![format!("err P501 unsupported rename {old}: trait methods and trait-impl members are not implemented")]);
                }
                // References are found syntactically; a file that does not parse hides them.
                let bad = g.parse_errors();
                if !bad.is_empty() {
                    let names: Vec<&str> = bad.iter().map(|(ns, _)| crate::index::display_ns(ns)).collect();
                    return Err(vec![format!(
                        "err P422 parse-error rename {old} {new}: ns {} does not parse, so references cannot be found reliably; fix it first (q check)",
                        names.join(" ")
                    )]);
                }
                // The new name must be unused. Renaming onto a name that is already bound at a
                // rewritten site (a local, a closure, an item, an import) or already referenced
                // elsewhere (a glob import, a std method) would silently rebind calls, and the
                // compiler would accept it. This is checked on tokens, not on scopes, so it
                // refuses more than strictly necessary.
                let is_method = d.raw.kind == Kind::Method;
                let mut used_in: BTreeSet<String> = BTreeSet::new();
                for (file, fi) in &g.findex {
                    let hit = fi.names.scoped.contains(new_ident)
                        || if is_method { fi.names.dot.contains(new_ident) } else { fi.names.bare.contains(new_ident) };
                    if hit {
                        let ns = g.file_mod.get(file).map(|m| m.join(".")).unwrap_or_default();
                        used_in.insert(crate::index::display_ns(&ns).to_string());
                    }
                }
                if is_method {
                    for other in &g.defs {
                        if other.raw.kind == Kind::Method && other.raw.ident.as_ref().map(|s| s.text.as_str()) == Some(new_ident) {
                            used_in.insert(other.name.clone());
                        }
                    }
                    if MACRO_CALLED_METHODS.contains(&new_ident) {
                        used_in.insert("std macros".to_string());
                    }
                }
                if !used_in.is_empty() {
                    let shown: Vec<String> = used_in.iter().take(6).cloned().collect();
                    return Err(vec![format!(
                        "err P409 name-in-use rename {old} {new}: `{new_ident}` already occurs in {}{}; a rename onto a name in use could silently rebind it, so pick a name that occurs nowhere (q grep \"\\b{new_ident}\\b\")",
                        shown.join(" "),
                        if used_in.len() > 6 { " ..." } else { "" }
                    )]);
                }
                let mut edits: BTreeSet<(String, usize, usize)> = BTreeSet::new();
                edits.insert((d.file.clone(), ident.start, ident.end));
                for r in &g.refs {
                    if !r.cands.contains(&i) || r.tok.text != old_ident {
                        continue;
                    }
                    // Only exactly resolved references are rewritten. `likely` (by-name) and
                    // ambiguous sites are listed and left for the compiler and the agent.
                    if r.certainty != Certainty::Exact {
                        let from = r.from.map(|f| g.defs[f].name.clone()).unwrap_or_default();
                        let cands: BTreeSet<&str> = r.cands.iter().map(|c| g.defs[*c].name.as_str()).collect();
                        let why = match (r.certainty, r.note) {
                            (Certainty::Likely, _) => "likely or-external".to_string(),
                            (_, "") => "ambiguous".to_string(),
                            (_, note) => format!("ambiguous {note}"),
                        };
                        warnings.push(format!(
                            "warn R010 ambiguous-site def {from} stmt {} {} not renamed ({why}); candidates {}",
                            r.stmt,
                            r.shown(),
                            cands.into_iter().collect::<Vec<_>>().join(" ")
                        ));
                        continue;
                    }
                    edits.insert((r.file.clone(), r.tok.start, r.tok.end));
                    if let Some(f) = r.from {
                        rewritten.insert(g.defs[f].name.clone());
                    }
                }
                let file_count = edits.iter().map(|e| e.0.clone()).collect::<BTreeSet<_>>().len();
                let sites = edits.len();
                for (file, start, end) in edits.iter().rev() {
                    let src = &files[file];
                    let new_src = replace_range(src, *start, *end, new_ident);
                    files.insert(file.clone(), new_src);
                }
                // names written earlier in this patch follow the rename
                let follow = |t: &str| -> String {
                    if t == old {
                        new.clone()
                    } else if let Some(rest) = t.strip_prefix(&format!("{old}.")) {
                        format!("{new}.{rest}")
                    } else {
                        t.to_string()
                    }
                };
                for t in touched.iter_mut() {
                    *t = follow(t);
                }
                rewritten = rewritten.iter().map(|t| follow(t)).collect();
                touched.push(new.clone());
                renames.push((old.clone(), new.clone(), sites, file_count));
            }
        }
    }
    warnings.sort();
    warnings.dedup();
    for t in &touched {
        rewritten.remove(t);
    }
    Ok(Applied { files, touched, renames, warnings, rewritten })
}

fn diags_for(state: &State, all: &BTreeMap<String, Vec<u8>>, g: &Graph) -> Result<Vec<Diag>, String> {
    if let Some(d) = state.cached_diags(&g.fingerprint) {
        return Ok(d);
    }
    sync_shadow(&state.shadow(), all).map_err(|e| format!("cannot prepare shadow copy: {e}"))?;
    match run_check(&state.shadow(), g) {
        CheckResult::Ran(d) => {
            state.store_diags(&g.fingerprint, &d);
            Ok(d)
        }
        CheckResult::Unavailable(why) => Err(why),
    }
}

fn load_cache(state: &State) -> Cache {
    crate::index::load_cache(&state.cache_path())
}

fn count(diags: &[&Diag]) -> (usize, usize) {
    let errors = diags.iter().filter(|d| d.is_error()).count();
    (errors, diags.len() - errors)
}

/// Fact delta between two graphs.
fn delta(g0: &Graph, g1: &Graph, renames: &[(String, String, usize, usize)]) -> (Vec<String>, usize) {
    let mut lines = Vec::new();
    let pairs: Vec<(String, String)> = renames.iter().map(|r| (r.0.clone(), r.1.clone())).collect();
    let mut changed: Vec<usize> = Vec::new();
    for (name, &i1) in &g1.by_name {
        let orig = orig_name(name, &pairs);
        match g0.get(&orig) {
            Some(i0) => {
                if orig != *name {
                    changed.push(i1);
                } else if g0.defs[i0].raw.iface_hash != g1.defs[i1].raw.iface_hash {
                    lines.push(format!("delta interface {name} changed iface @{}", g1.defs[i1].raw.iguard()));
                    changed.push(i1);
                }
            }
            None => lines.push(format!("delta added {name}")),
        }
    }
    let after_orig: BTreeSet<String> = g1.by_name.keys().map(|n| orig_name(n, &pairs)).collect();
    for name in g0.by_name.keys() {
        if !after_orig.contains(name) {
            lines.push(format!("delta removed {name}"));
            // dependents of a removed definition are found in the old graph
        }
    }
    for (old, new, sites, files) in renames {
        lines.push(format!("delta renamed {old} -> {new} sites {sites} files {files}"));
    }
    // "none changed" is a promise that no caller can be affected: only for pure body edits
    if lines.is_empty() {
        lines.insert(0, "delta interface none changed".to_string());
    }
    let mut dependents: BTreeSet<usize> = BTreeSet::new();
    for &c in &changed {
        dependents.extend(g1.dependents(c));
    }
    for c in &changed {
        dependents.remove(c);
    }
    (lines, dependents.len())
}

fn push_diags(out: &mut String, diags: &[&Diag], limit: usize) {
    let mut sorted: Vec<&&Diag> = diags.iter().collect();
    sorted.sort_by_key(|d| (!d.is_error(), (**d).clone()));
    for d in sorted.iter().take(limit) {
        out.push_str(&d.render());
        out.push('\n');
    }
    if sorted.len() > limit {
        out.push_str(&format!("truncated shown {limit} of {} diagnostics\n", sorted.len()));
    }
}

pub fn run_patch(ws: &Path, state: &State, session: &str, patch: &Patch) -> (String, bool) {
    let Some(_lock) = state.lock() else {
        return ("err P423 locked another argot-graph process holds the workspace lock\n".into(), false);
    };
    let mut readset: Option<BTreeMap<String, String>> = None;
    for _attempt in 0..3 {
        let all = read_workspace(ws);
        let mut cache = load_cache(state);
        let g0 = Graph::build(rust_sources(&all), &mut cache);
        cache.files.extend(g0.findex.clone());

        if let Some(rs) = &readset {
            let mut errs = Vec::new();
            for (name, hash) in rs {
                let now = g0.get(name).map(|i| g0.defs[i].raw.iface_hash.clone());
                if now.as_deref() != Some(hash.as_str()) {
                    errs.push(format!(
                        "err P412 read-set-changed def {name} interface changed while the patch was being checked; re-read and resend\n"
                    ));
                }
            }
            if !errs.is_empty() {
                return (format!("{}rejected P412 read-set-changed; nothing written\n", errs.concat()), false);
            }
        }

        let applied = match apply(&g0, &patch.ops, &mut cache) {
            Ok(a) => a,
            Err(errs) => {
                let code = errs[0].split_whitespace().nth(1).unwrap_or("P400").to_string();
                return (format!("{}\nrejected {code}; nothing written\n", errs.join("\n")), false);
            }
        };
        let g1 = Graph::build(applied.files.clone(), &mut cache);

        if readset.is_none() {
            let pairs: Vec<(String, String)> = applied.renames.iter().map(|r| (r.0.clone(), r.1.clone())).collect();
            let targets: BTreeSet<String> = applied.touched.iter().map(|t| orig_name(t, &pairs)).collect();
            let mut rs = BTreeMap::new();
            for t in &applied.touched {
                let mut dep_names: Vec<String> = Vec::new();
                if let Some(i) = g1.get(t) {
                    let (sure, maybe) = g1.deps(i);
                    dep_names.extend(sure.iter().chain(maybe.iter()).map(|d| orig_name(&g1.defs[*d].name, &pairs)));
                }
                if let Some(i) = g0.get(&orig_name(t, &pairs)) {
                    let (sure, maybe) = g0.deps(i);
                    dep_names.extend(sure.iter().chain(maybe.iter()).map(|d| g0.defs[*d].name.clone()));
                }
                for n in dep_names {
                    if targets.contains(&n) || targets.iter().any(|t| n.starts_with(&format!("{t}."))) {
                        continue;
                    }
                    if let Some(i) = g0.get(&n) {
                        rs.insert(n, g0.defs[i].raw.iface_hash.clone());
                    }
                }
            }
            // Cross-invocation write skew: every dependency this session has read must still
            // have the interface it was shown. An explicit `read` line asserts the current one.
            let seen = state.seen(session);
            let mut explicit: Vec<(String, String)> = Vec::new();
            for op in &patch.ops {
                if let Op::Read { name, .. } = op {
                    if let Some(i) = g0.get(name) {
                        rs.insert(name.clone(), g0.defs[i].raw.iface_hash.clone());
                        explicit.push((name.clone(), g0.defs[i].raw.iface_hash.clone()));
                    }
                }
            }
            let mut errs = String::new();
            for (name, hash) in &rs {
                if explicit.iter().any(|(n, _)| n == name) {
                    continue;
                }
                if let Some(was) = seen.get(name) {
                    if was != hash {
                        errs.push_str(&format!(
                            "err P412 read-set-changed def {name} interface changed since this session last read it (read @{} current @{}); re-read it with q card {name}, make sure your edit still fits, resend\n",
                            guard_of(was),
                            guard_of(hash)
                        ));
                    }
                }
            }
            if !errs.is_empty() {
                return (format!("{errs}rejected P412 read-set-changed; nothing written\n"), false);
            }
            state.mark_seen(session, &explicit);
            readset = Some(rs);
        }

        // Check before and after on the shadow copy; the workspace itself is not touched yet.
        let before = match diags_for(state, &all, &g0) {
            Ok(d) => d,
            Err(why) => return (format!("err P503 cargo-unavailable {why}\nrejected P503; nothing written\n"), false),
        };
        let mut all_after = all.clone();
        let mut changed_files: Vec<String> = Vec::new();
        for (path, text) in &applied.files {
            if all.get(path).map(|b| b.as_slice()) != Some(text.as_bytes()) {
                all_after.insert(path.clone(), text.clone().into_bytes());
                changed_files.push(path.clone());
            }
        }
        let after = match diags_for(state, &all_after, &g1) {
            Ok(d) => d,
            Err(why) => return (format!("err P503 cargo-unavailable {why}\nrejected P503; nothing written\n"), false),
        };
        let before_keys: BTreeSet<_> = before.iter().map(|d| d.key()).collect();
        let new_diags: Vec<&Diag> = after.iter().filter(|d| !before_keys.contains(&d.key())).collect();
        let all_refs: Vec<&Diag> = after.iter().collect();
        let (total_errors, total_warnings) = count(&all_refs);
        let (new_errors, new_warnings) = count(&new_diags);
        let failed = total_errors > 0;
        let write = !patch.dryrun && (!failed || patch.allow_broken);

        let mut out = String::new();
        if write {
            // Final validation: the workspace must still be the one the patch was checked against.
            let now = read_workspace(ws);
            let g_now = Graph::build(rust_sources(&now), &mut cache);
            if g_now.fingerprint != g0.fingerprint {
                continue;
            }
            let mut backups: Vec<(String, Vec<u8>)> = Vec::new();
            let mut failure: Option<String> = None;
            for path in &changed_files {
                let target = ws.join(path);
                let tmp = ws.join(format!("{path}.argot-tmp"));
                let result = fs::write(&tmp, applied.files[path].as_bytes()).and_then(|_| fs::rename(&tmp, &target));
                match result {
                    Ok(()) => backups.push((path.clone(), all[path].clone())),
                    Err(e) => {
                        let _ = fs::remove_file(&tmp);
                        failure = Some(format!("{path}: {e}"));
                        break;
                    }
                }
            }
            if let Some(why) = failure {
                for (path, bytes) in backups {
                    let _ = fs::write(ws.join(path), bytes);
                }
                return (format!("err P500 write-failed {why}\nrejected P500; rolled back, nothing written\n"), false);
            }
            state.set_checkpoint(&g1);
            let c = state.next_commit();
            out.push_str(&format!("ok c:{c}{}\n", if failed { " broken" } else { "" }));
        } else if patch.dryrun {
            out.push_str(if failed { "rejected dryrun build-failed; nothing written\n" } else { "ok dryrun; nothing written\n" });
        } else {
            out.push_str("rejected P500 build-failed; rolled back, nothing written\n");
        }
        if write || (patch.dryrun && !failed) {
            for t in &applied.touched {
                if let Some(i) = g1.get(t) {
                    out.push_str(&format!("guard {t} @{}\n", g1.defs[i].raw.guard()));
                }
            }
            // definitions a rename rewrote: their guards changed too
            for (k, t) in applied.rewritten.iter().enumerate() {
                if k == 20 {
                    out.push_str(&format!("truncated shown 20 of {} touched definitions\n", applied.rewritten.len()));
                    break;
                }
                if let Some(i) = g1.get(t) {
                    out.push_str(&format!("touched {t} @{}\n", g1.defs[i].raw.guard()));
                }
            }
        }
        let (lines, dependents) = delta(&g0, &g1, &applied.renames);
        let iface_total = lines.iter().filter(|l| l.starts_with("delta interface")).count();
        let mut iface_shown = 0;
        for l in lines {
            if l.starts_with("delta interface") {
                iface_shown += 1;
                if iface_shown > 12 {
                    continue;
                }
            }
            out.push_str(&l);
            out.push('\n');
        }
        if iface_total > 12 {
            out.push_str(&format!("truncated shown 12 of {iface_total} interface changes\n"));
        }
        out.push_str(&format!("delta dependents {dependents} rechecked\n"));
        out.push_str(&format!(
            "delta diagnostics new {new_errors} errors {new_warnings} warnings; total {total_errors} errors {total_warnings} warnings\n"
        ));
        push_diags(&mut out, &new_diags, 20);
        for w in &applied.warnings {
            out.push_str(w);
            out.push('\n');
        }
        return (out, !failed || (write && patch.allow_broken));
    }
    ("err P409 workspace-busy files kept changing while the patch was being checked; nothing written\n".into(), false)
}

/// `q check`: cargo diagnostics for the files as they are now, plus the fact delta against the
/// checkpoint (last commit, last `checkpoint` record, or first contact with the workspace).
pub fn run_check_query(ws: &Path, state: &State, budget: usize) -> (String, bool) {
    let Some(_lock) = state.lock() else {
        return ("err P423 locked another argot-graph process holds the workspace lock\n".into(), false);
    };
    let all = read_workspace(ws);
    let mut cache = load_cache(state);
    let g = Graph::build(rust_sources(&all), &mut cache);
    let diags = match diags_for(state, &all, &g) {
        Ok(d) => d,
        Err(why) => return (format!("err P503 cargo-unavailable {why}\n"), false),
    };
    let mut out = Out::new(budget);
    let refs: Vec<&Diag> = diags.iter().collect();
    let (errors, warnings) = count(&refs);
    out.push(&format!("check {}", if errors > 0 { "failed" } else { "ok" }));
    let cp = state.checkpoint().unwrap_or_default();
    let mut changed: BTreeSet<usize> = BTreeSet::new();
    let mut lines = Vec::new();
    for (name, &i) in &g.by_name {
        match cp.defs.get(name) {
            Some((iface, body)) => {
                if *iface != g.defs[i].raw.iface_hash {
                    lines.push(format!("delta interface {name} changed"));
                    changed.insert(i);
                } else if *body != g.defs[i].raw.body_hash {
                    lines.push(format!("delta body {name} changed"));
                }
            }
            None => lines.push(format!("delta added {name}")),
        }
    }
    for name in cp.defs.keys() {
        if g.get(name).is_none() {
            lines.push(format!("delta removed {name}"));
        }
    }
    if lines.is_empty() {
        lines.push("delta none since checkpoint".to_string());
    }
    let mut dependents: BTreeSet<usize> = BTreeSet::new();
    for &c in &changed {
        dependents.extend(g.dependents(c));
    }
    for l in lines {
        out.push(&l);
    }
    out.push(&format!("delta dependents {} rechecked", dependents.difference(&changed).count()));
    out.push(&format!("delta diagnostics total {errors} errors {warnings} warnings"));
    let mut sorted: Vec<&Diag> = diags.iter().collect();
    sorted.sort_by_key(|d| (!d.is_error(), (*d).clone()));
    for d in sorted {
        out.push(&d.render());
    }
    (out.finish("raise budget"), errors == 0)
}
