//! Workspace scan, per-file cache and cross-file name resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::parse::{parse_file, BlockUse, FileIndex, Kind, RawDef, RawRef, Recv, Seg};
use crate::util::sha_hex;

const CACHE_VERSION: u32 = 6;

/// Method names so common on std types that a by-name match proves nothing.
const COMMON_STD_METHODS: &[&str] = &[
    "new", "len", "is_empty", "get", "get_mut", "insert", "remove", "push", "pop", "clear", "contains",
    "contains_key", "iter", "iter_mut", "into_iter", "keys", "values", "entry", "extend", "clone", "cmp",
    "eq", "fmt", "default", "from", "into", "as_str", "as_ref", "to_string", "to_owned", "unwrap",
    "expect", "map", "filter", "next", "first", "last", "sort", "join", "split", "trim", "parse", "find",
    "take", "skip", "sum", "count", "min", "max", "abs", "is_some", "is_none", "is_ok", "is_err", "ok",
    "read", "write", "flush", "close", "lock", "send", "recv", "hash", "drop", "start", "end", "add", "sub",
];

#[derive(Serialize, Deserialize, Default)]
pub struct Cache {
    pub version: u32,
    pub files: BTreeMap<String, FileIndex>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Certainty {
    /// Resolved through a path, `self`, or a declared receiver type.
    Exact,
    /// Method call on a receiver of unknown type; exactly one workspace method has that name.
    Likely,
    /// Method call on a receiver of unknown type; several workspace methods have that name.
    Ambiguous,
}

#[derive(Clone, Debug)]
pub struct Ref {
    /// Referencing definition; `None` for `use` declarations.
    pub from: Option<usize>,
    pub cands: Vec<usize>,
    pub certainty: Certainty,
    pub call: bool,
    pub file: String,
    pub tok: Seg,
    pub stmt: u32,
    /// true for `.name()` method calls, false for paths
    pub method: bool,
    /// Why a path reference is not exact: `or-local` (a local binding of that name may be in
    /// effect) or `or-glob` (a block-scoped glob import may provide the name).
    pub note: &'static str,
}

impl Ref {
    /// How the referencing token reads in a record: `.name()` or `name`.
    pub fn shown(&self) -> String {
        if self.method { format!(".{}()", self.tok.text) } else { self.tok.text.clone() }
    }
}

pub struct Def {
    pub name: String,
    pub ns: String,
    pub file: String,
    pub raw: RawDef,
    /// For members: the type or trait definition they belong to.
    pub owner: Option<usize>,
    pub parent: Option<usize>,
}

pub struct Graph {
    pub files: BTreeMap<String, String>,
    pub findex: BTreeMap<String, FileIndex>,
    pub defs: Vec<Def>,
    pub by_name: BTreeMap<String, usize>,
    pub refs: Vec<Ref>,
    pub modules: BTreeSet<String>,
    /// file -> module path
    pub file_mod: BTreeMap<String, Vec<String>>,
    pub fingerprint: String,
    pub reparsed: Vec<String>,
}

/// Reads every file of the workspace that matters to cargo (skips target/, hidden directories).
pub fn read_workspace(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let dir = root.join(&rel);
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            let rel_child = rel.join(&name);
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                stack.push(rel_child);
            } else if ft.is_file() {
                if let Ok(bytes) = fs::read(entry.path()) {
                    out.insert(rel_child.to_string_lossy().replace('\\', "/"), bytes);
                }
            }
        }
    }
    out
}

pub fn rust_sources(all: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, String> {
    all.iter()
        .filter(|(p, _)| p.ends_with(".rs") || p.ends_with("Cargo.toml"))
        .filter_map(|(p, b)| String::from_utf8(b.clone()).ok().map(|s| (p.clone(), s)))
        .collect()
}

struct Package {
    dir: String,
    lib_name: String,
}

fn toml_name(text: &str, section: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_section = line == format!("[{section}]");
            continue;
        }
        if in_section {
            if let Some(rest) = line.strip_prefix("name") {
                let rest = rest.trim_start();
                if let Some(value) = rest.strip_prefix('=') {
                    return Some(value.trim().trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

fn module_of(rel: &str) -> Vec<String> {
    let parts: Vec<&str> = rel.trim_end_matches(".rs").split('/').collect();
    let mut out: Vec<String> = Vec::new();
    match parts.as_slice() {
        ["src", "lib"] => {}
        ["src", rest @ ..] => out.extend(rest.iter().map(|s| s.to_string())),
        other => out.extend(other.iter().map(|s| s.to_string())),
    }
    if out.last().map(|s| s.as_str()) == Some("mod") {
        out.pop();
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Entity {
    Module(Vec<String>),
    Def(usize),
    Unknown,
}

impl Graph {
    pub fn load(root: &Path, cache_path: &Path) -> Graph {
        let all = read_workspace(root);
        let sources = rust_sources(&all);
        let mut cache = load_cache(cache_path);
        let graph = Graph::build(sources, &mut cache);
        if !graph.reparsed.is_empty() || cache.files.len() != graph.findex.len() {
            cache.files = graph.findex.clone();
            save_cache(cache_path, &cache);
        }
        graph
    }

    /// Builds the graph from in-memory sources (paths relative to the workspace root).
    pub fn build(sources: BTreeMap<String, String>, cache: &mut Cache) -> Graph {
        // Packages.
        let mut packages: Vec<Package> = Vec::new();
        for (path, text) in &sources {
            if path.ends_with("Cargo.toml") {
                if let Some(name) = toml_name(text, "package") {
                    let dir = path.trim_end_matches("Cargo.toml").trim_end_matches('/').to_string();
                    let lib_name = toml_name(text, "lib").unwrap_or_else(|| name.replace('-', "_"));
                    packages.push(Package { dir, lib_name });
                }
            }
        }
        packages.sort_by(|a, b| b.dir.len().cmp(&a.dir.len()));
        let multi = packages.len() > 1;

        let mut g = Graph {
            files: BTreeMap::new(),
            findex: BTreeMap::new(),
            defs: Vec::new(),
            by_name: BTreeMap::new(),
            refs: Vec::new(),
            modules: BTreeSet::new(),
            file_mod: BTreeMap::new(),
            fingerprint: String::new(),
            reparsed: Vec::new(),
        };
        let mut crate_roots: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut file_crate_root: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut fp = String::new();
        for (path, text) in &sources {
            fp.push_str(path);
            fp.push('\0');
            fp.push_str(&sha_hex(text.as_bytes()));
            fp.push('\n');
            if !path.ends_with(".rs") {
                continue;
            }
            let Some(pkg) = packages.iter().find(|p| p.dir.is_empty() || path.starts_with(&format!("{}/", p.dir))) else {
                continue;
            };
            let rel = if pkg.dir.is_empty() { path.as_str() } else { &path[pkg.dir.len() + 1..] };
            let root: Vec<String> = if multi { vec![pkg.lib_name.clone()] } else { Vec::new() };
            crate_roots.insert(pkg.lib_name.clone(), root.clone());
            let mut module = root.clone();
            module.extend(module_of(rel));
            let hash = sha_hex(text.as_bytes());
            let fi = match cache.files.get(path) {
                Some(fi) if fi.hash == hash => fi.clone(),
                _ => {
                    g.reparsed.push(path.clone());
                    parse_file(text)
                }
            };
            for depth in 0..=module.len() {
                g.modules.insert(module[..depth].join("."));
            }
            for (inline, _, _) in &fi.inline_mods {
                let mut m = module.clone();
                m.extend(inline.iter().cloned());
                g.modules.insert(m.join("."));
            }
            g.file_mod.insert(path.clone(), module);
            file_crate_root.insert(path.clone(), root);
            g.findex.insert(path.clone(), fi);
            g.files.insert(path.clone(), text.clone());
        }
        g.fingerprint = sha_hex(fp.as_bytes());
        for (path, text) in &sources {
            if !path.ends_with(".rs") {
                g.files.insert(path.clone(), text.clone());
            }
        }

        // Definitions.
        let mut file_def_base: BTreeMap<String, usize> = BTreeMap::new();
        for (path, fi) in &g.findex {
            let module = &g.file_mod[path];
            file_def_base.insert(path.clone(), g.defs.len());
            let base = g.defs.len();
            for raw in &fi.defs {
                let mut parts = module.clone();
                parts.push(raw.local.clone());
                let mut name = parts.join(".");
                if g.by_name.contains_key(&name) {
                    let mut n = 2;
                    while g.by_name.contains_key(&format!("{name}#{n}")) {
                        n += 1;
                    }
                    name = format!("{name}#{n}");
                }
                let mut ns = module.clone();
                ns.extend(raw.module.iter().cloned());
                g.by_name.insert(name.clone(), g.defs.len());
                g.defs.push(Def {
                    name,
                    ns: ns.join("."),
                    file: path.clone(),
                    raw: raw.clone(),
                    owner: None,
                    parent: raw.parent.map(|p| base + p),
                });
            }
        }

        // Owners of members: the type an impl is for, or the trait.
        let resolver = Resolver { g: &g, crate_roots: &crate_roots, file_crate_root: &file_crate_root };
        let mut owners: Vec<Option<usize>> = vec![None; g.defs.len()];
        for (i, d) in g.defs.iter().enumerate() {
            let container = if d.raw.kind == Kind::Impl { Some(i) } else { d.parent };
            let Some(c) = container else { continue };
            let cd = &g.defs[c];
            owners[i] = if cd.raw.kind == Kind::Trait {
                Some(c)
            } else if let Some(ty) = &cd.raw.impl_type {
                let scope = Scope { file: &cd.file, inline: &cd.raw.module, self_type: None };
                match resolver.resolve_path(&scope, &ty.iter().map(|s| s.text.clone()).collect::<Vec<_>>(), &owners, 0).last() {
                    Some(Entity::Def(t)) => Some(*t),
                    _ => None,
                }
            } else {
                None
            };
        }

        // References.
        let mut refs = Vec::new();
        for (i, d) in g.defs.iter().enumerate() {
            let scope = Scope { file: &d.file, inline: &d.raw.module, self_type: owners[i] };
            for raw in &d.raw.refs {
                match raw {
                    RawRef::Path { segs, call, stmt, shadowed } => {
                        let names: Vec<String> = segs.iter().map(|s| s.text.clone()).collect();
                        let pos = segs[0].start;
                        let enclosing = |u: &&BlockUse| u.start <= pos && pos < u.end;
                        // innermost block-scoped `use` that binds the first segment
                        let named = d
                            .raw
                            .block_uses
                            .iter()
                            .filter(enclosing)
                            .filter(|u| !u.glob && u.alias == names[0])
                            .min_by_key(|u| u.end - u.start);
                        let mut note = if *shadowed { "or-local" } else { "" };
                        let mut extra: Vec<usize> = Vec::new();
                        let ents = match named {
                            Some(u) => {
                                let path: Vec<String> = u.path.iter().map(|s| s.text.clone()).collect();
                                let first = resolver.resolve_use(&scope, &path, &owners).last().cloned().unwrap_or(Entity::Unknown);
                                resolver.continue_from(first, &names[1..], &owners)
                            }
                            None => resolver.resolve_path(&scope, &names, &owners, 0),
                        };
                        // Block-scoped glob imports: the name may come from the glob instead.
                        for u in d.raw.block_uses.iter().filter(enclosing).filter(|u| u.glob) {
                            if named.map_or(false, |n| n.end - n.start <= u.end - u.start) {
                                continue;
                            }
                            let path: Vec<String> = u.path.iter().map(|s| s.text.clone()).collect();
                            match resolver.resolve_use(&scope, &path, &owners).last() {
                                Some(Entity::Module(m)) => match resolver.step(&Entity::Module(m.clone()), &names[0], &owners) {
                                    Entity::Unknown => {}
                                    Entity::Def(t) => {
                                        if ents.first() != Some(&Entity::Def(t)) {
                                            note = "or-glob";
                                            extra.push(t);
                                        }
                                    }
                                    other => {
                                        if ents.first() != Some(&other) {
                                            note = "or-glob";
                                        }
                                    }
                                },
                                // an external crate, an enum's variants ...: cannot tell
                                _ => note = "or-glob",
                            }
                        }
                        let certainty = if note.is_empty() { Certainty::Exact } else { Certainty::Ambiguous };
                        let mut emitted_first = false;
                        for (k, ent) in ents.iter().enumerate() {
                            if let Entity::Def(t) = ent {
                                let mut cands = vec![*t];
                                if k == 0 {
                                    emitted_first = true;
                                    cands.extend(extra.iter().copied());
                                }
                                refs.push(Ref {
                                    from: Some(i),
                                    cands,
                                    certainty,
                                    call: *call && k + 1 == segs.len(),
                                    file: d.file.clone(),
                                    tok: segs[k].clone(),
                                    stmt: *stmt,
                                    method: false,
                                    note,
                                });
                            }
                        }
                        if !emitted_first && !extra.is_empty() {
                            refs.push(Ref {
                                from: Some(i),
                                cands: extra,
                                certainty,
                                call: *call && segs.len() == 1,
                                file: d.file.clone(),
                                tok: segs[0].clone(),
                                stmt: *stmt,
                                method: false,
                                note,
                            });
                        }
                    }
                    RawRef::Method { name, recv, stmt } => {
                        let (cands, certainty) = resolver.resolve_method(&scope, &name.text, recv, &owners);
                        if !cands.is_empty() {
                            refs.push(Ref {
                                from: Some(i),
                                cands,
                                certainty,
                                call: true,
                                file: d.file.clone(),
                                tok: name.clone(),
                                stmt: *stmt,
                                method: true,
                                note: "",
                            });
                        }
                    }
                }
            }
            // the paths of block-scoped `use` declarations are references too
            for u in &d.raw.block_uses {
                let names: Vec<String> = u.path.iter().map(|s| s.text.clone()).collect();
                let ents = resolver.resolve_use(&scope, &names, &owners);
                for (k, ent) in ents.iter().enumerate() {
                    if let Entity::Def(t) = ent {
                        refs.push(Ref {
                            from: Some(i),
                            cands: vec![*t],
                            certainty: Certainty::Exact,
                            call: false,
                            file: d.file.clone(),
                            tok: u.path[k].clone(),
                            stmt: u.stmt,
                            method: false,
                            note: "",
                        });
                    }
                }
            }
        }
        for (path, fi) in &g.findex {
            for u in &fi.uses {
                let scope = Scope { file: path, inline: &u.module, self_type: None };
                let names: Vec<String> = u.path.iter().map(|s| s.text.clone()).collect();
                let ents = resolver.resolve_use(&scope, &names, &owners);
                for (k, ent) in ents.iter().enumerate() {
                    if let Entity::Def(t) = ent {
                        refs.push(Ref {
                            from: None,
                            cands: vec![*t],
                            certainty: Certainty::Exact,
                            call: false,
                            file: path.clone(),
                            tok: u.path[k].clone(),
                            stmt: 0,
                            method: false,
                            note: "",
                        });
                    }
                }
            }
        }
        for (i, owner) in owners.into_iter().enumerate() {
            g.defs[i].owner = owner;
        }
        g.refs = refs;
        g
    }

    /// Namespaces whose file does not parse cleanly: (namespace, error count).
    pub fn parse_errors(&self) -> Vec<(String, usize)> {
        self.findex
            .iter()
            .filter(|(_, fi)| fi.parse_errors > 0)
            .map(|(file, fi)| (self.file_mod.get(file).map(|m| m.join(".")).unwrap_or_default(), fi.parse_errors))
            .collect()
    }

    pub fn get(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    /// Exact name, or a unique dotted suffix. Returns candidates when ambiguous or unknown.
    pub fn lookup(&self, name: &str) -> Result<usize, Vec<String>> {
        if let Some(i) = self.get(name) {
            return Ok(i);
        }
        let suffix = format!(".{name}");
        let mut hits: Vec<usize> = (0..self.defs.len()).filter(|i| self.defs[*i].name.ends_with(&suffix)).collect();
        if hits.len() > 1 && hits.iter().any(|i| self.defs[*i].raw.kind != Kind::Impl) {
            hits.retain(|i| self.defs[*i].raw.kind != Kind::Impl);
        }
        if hits.len() == 1 {
            return Ok(hits[0]);
        }
        let mut names: Vec<String> = hits.iter().map(|i| self.defs[*i].name.clone()).collect();
        if names.is_empty() {
            let last = name.rsplit('.').next().unwrap_or(name);
            names = self
                .defs
                .iter()
                .filter(|d| d.name.rsplit('.').next() == Some(last))
                .map(|d| d.name.clone())
                .collect();
        }
        names.sort();
        Err(names)
    }

    /// Text before the item itself: doc comments and attributes.
    pub fn lead(&self, i: usize) -> &str {
        let d = &self.defs[i];
        &self.files[&d.file][d.raw.start..d.raw.item_start]
    }

    pub fn members(&self, i: usize) -> Vec<usize> {
        (0..self.defs.len()).filter(|m| self.defs[*m].parent == Some(i)).collect()
    }

    /// Innermost definition containing a byte offset of a file.
    pub fn def_at(&self, file: &str, offset: usize) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, d) in self.defs.iter().enumerate() {
            if d.file == file && offset >= d.raw.start && offset < d.raw.end {
                if best.map_or(true, |b| d.raw.end - d.raw.start <= self.defs[b].raw.end - self.defs[b].raw.start) {
                    best = Some(i);
                }
            }
        }
        best
    }

    /// Namespace of a file position that is outside any definition.
    pub fn ns_at(&self, file: &str, offset: usize) -> String {
        let mut ns = self.file_mod.get(file).cloned().unwrap_or_default();
        if let Some(fi) = self.findex.get(file) {
            let mut best: Option<&(Vec<String>, usize, usize)> = None;
            for m in &fi.inline_mods {
                if offset >= m.1 && offset < m.2 && best.map_or(true, |b| m.0.len() > b.0.len()) {
                    best = Some(m);
                }
            }
            if let Some(m) = best {
                ns.extend(m.0.iter().cloned());
            }
        }
        ns.join(".")
    }

    /// Definitions `i` depends on: (resolved, ambiguous candidates).
    pub fn deps(&self, i: usize) -> (Vec<usize>, Vec<usize>) {
        let mut sure = Vec::new();
        let mut maybe = Vec::new();
        for r in &self.refs {
            if r.from != Some(i) {
                continue;
            }
            for c in &r.cands {
                if *c == i {
                    continue;
                }
                let list = if r.certainty == Certainty::Ambiguous { &mut maybe } else { &mut sure };
                if !list.contains(c) {
                    list.push(*c);
                }
            }
        }
        maybe.retain(|c| !sure.contains(c));
        (sure, maybe)
    }

    /// Definitions that reference `i` (any certainty), excluding itself.
    pub fn dependents(&self, i: usize) -> BTreeSet<usize> {
        self.refs
            .iter()
            .filter(|r| r.cands.contains(&i))
            .filter_map(|r| r.from)
            .filter(|f| *f != i)
            .collect()
    }
}

pub fn display_ns(ns: &str) -> &str {
    if ns.is_empty() { "(root)" } else { ns }
}

pub fn in_ns(name: &str, prefix: &str) -> bool {
    prefix.is_empty() || name == prefix || name.starts_with(&format!("{prefix}."))
}

pub fn load_cache(path: &Path) -> Cache {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Cache>(&b).ok())
        .filter(|c| c.version == CACHE_VERSION)
        .unwrap_or(Cache { version: CACHE_VERSION, files: BTreeMap::new() })
}

fn save_cache(path: &Path, cache: &Cache) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(bytes) = serde_json::to_vec(cache) {
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        if fs::write(&tmp, bytes).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
}

struct Scope<'a> {
    file: &'a str,
    inline: &'a [String],
    self_type: Option<usize>,
}

struct Resolver<'a> {
    g: &'a Graph,
    crate_roots: &'a BTreeMap<String, Vec<String>>,
    file_crate_root: &'a BTreeMap<String, Vec<String>>,
}

impl<'a> Resolver<'a> {
    fn module_path(&self, scope: &Scope) -> Vec<String> {
        let mut m = self.g.file_mod.get(scope.file).cloned().unwrap_or_default();
        m.extend(scope.inline.iter().cloned());
        m
    }

    fn def_named(&self, module: &[String], seg: &str) -> Option<usize> {
        let mut parts = module.to_vec();
        parts.push(seg.to_string());
        self.g.get(&parts.join("."))
    }

    fn is_module(&self, module: &[String], seg: &str) -> bool {
        let mut parts = module.to_vec();
        parts.push(seg.to_string());
        self.g.modules.contains(&parts.join("."))
    }

    /// Members named `seg` of the type or trait `owner`. Inherent members win.
    fn member(&self, owner: usize, seg: &str, owners: &[Option<usize>]) -> Vec<usize> {
        let all: Vec<usize> = (0..self.g.defs.len())
            .filter(|i| {
                let d = &self.g.defs[*i];
                owners[*i] == Some(owner)
                    && d.raw.kind != Kind::Impl
                    && d.raw.ident.as_ref().map(|s| s.text.as_str()) == Some(seg)
            })
            .collect();
        let inherent: Vec<usize> = all.iter().copied().filter(|i| self.g.defs[*i].raw.impl_trait.is_none()).collect();
        if !inherent.is_empty() { inherent } else { all }
    }

    fn step(&self, ent: &Entity, seg: &str, owners: &[Option<usize>]) -> Entity {
        match ent {
            Entity::Module(m) => {
                if seg == "super" {
                    let mut p = m.clone();
                    p.pop();
                    return Entity::Module(p);
                }
                if seg == "self" {
                    return ent.clone();
                }
                if let Some(d) = self.def_named(m, seg) {
                    Entity::Def(d)
                } else if self.is_module(m, seg) {
                    let mut p = m.clone();
                    p.push(seg.to_string());
                    Entity::Module(p)
                } else {
                    // a name re-exported or imported by that module
                    self.imported(m, seg, owners, 0)
                }
            }
            Entity::Def(d) => {
                let members = self.member(*d, seg, owners);
                if members.len() == 1 { Entity::Def(members[0]) } else { Entity::Unknown }
            }
            Entity::Unknown => Entity::Unknown,
        }
    }

    /// Looks a name up among the `use` declarations of a module (given by full path).
    fn imported(&self, module: &[String], seg: &str, owners: &[Option<usize>], depth: usize) -> Entity {
        if depth > 4 {
            return Entity::Unknown;
        }
        let mut globs: Vec<Entity> = Vec::new();
        for (file, fi) in &self.g.findex {
            let fm = &self.g.file_mod[file];
            if module.len() < fm.len() || module[..fm.len()] != fm[..] {
                continue;
            }
            let inline = &module[fm.len()..];
            for u in fi.uses.iter().filter(|u| u.module == inline) {
                let scope = Scope { file, inline, self_type: None };
                if u.glob {
                    let names: Vec<String> = u.path.iter().map(|s| s.text.clone()).collect();
                    if let Some(Entity::Module(m)) = self.resolve_use_d(&scope, &names, owners, depth + 1).last() {
                        if m != module {
                            globs.push(Entity::Module(m.clone()));
                        }
                    }
                } else if u.alias == seg {
                    let names: Vec<String> = u.path.iter().map(|s| s.text.clone()).collect();
                    return self.resolve_use_d(&scope, &names, owners, depth + 1).last().cloned().unwrap_or(Entity::Unknown);
                }
            }
        }
        let mut found: Vec<Entity> = Vec::new();
        for glob in globs {
            if let Entity::Module(m) = &glob {
                let ent = if let Some(d) = self.def_named(m, seg) {
                    Entity::Def(d)
                } else if self.is_module(m, seg) {
                    let mut p = m.clone();
                    p.push(seg.to_string());
                    Entity::Module(p)
                } else {
                    self.imported(m, seg, owners, depth + 1)
                };
                if ent != Entity::Unknown && !found.contains(&ent) {
                    found.push(ent);
                }
            }
        }
        if found.len() == 1 { found.remove(0) } else { Entity::Unknown }
    }

    fn first(&self, scope: &Scope, seg: &str, owners: &[Option<usize>], depth: usize, in_use: bool) -> Entity {
        let cur = self.module_path(scope);
        let root = self.file_crate_root.get(scope.file).cloned().unwrap_or_default();
        match seg {
            "crate" => return Entity::Module(root),
            "self" => return Entity::Module(cur),
            "super" => {
                let mut p = cur;
                p.pop();
                return Entity::Module(p);
            }
            "Self" => return scope.self_type.map(Entity::Def).unwrap_or(Entity::Unknown),
            _ => {}
        }
        if !in_use {
            if let Some(d) = self.def_named(&cur, seg) {
                return Entity::Def(d);
            }
            let imported = self.imported(&cur, seg, owners, depth);
            if imported != Entity::Unknown {
                return imported;
            }
            if self.is_module(&cur, seg) {
                let mut p = cur;
                p.push(seg.to_string());
                return Entity::Module(p);
            }
        }
        if let Some(root) = self.crate_roots.get(seg) {
            return Entity::Module(root.clone());
        }
        if in_use {
            // 2018 edition: a `use` path may also start with a name in the current module
            if let Some(d) = self.def_named(&cur, seg) {
                return Entity::Def(d);
            }
            if self.is_module(&cur, seg) {
                let mut p = cur;
                p.push(seg.to_string());
                return Entity::Module(p);
            }
        }
        Entity::Unknown
    }

    /// One entity per path prefix.
    fn resolve_path(&self, scope: &Scope, segs: &[String], owners: &[Option<usize>], depth: usize) -> Vec<Entity> {
        self.resolve_inner(scope, segs, owners, depth, false)
    }

    /// Entities for the rest of a path whose first segment is already resolved.
    fn continue_from(&self, first: Entity, rest: &[String], owners: &[Option<usize>]) -> Vec<Entity> {
        let mut out = vec![first.clone()];
        let mut ent = first;
        for seg in rest {
            ent = self.step(&ent, seg, owners);
            out.push(ent.clone());
        }
        out
    }

    fn resolve_use(&self, scope: &Scope, segs: &[String], owners: &[Option<usize>]) -> Vec<Entity> {
        self.resolve_use_d(scope, segs, owners, 0)
    }

    fn resolve_use_d(&self, scope: &Scope, segs: &[String], owners: &[Option<usize>], depth: usize) -> Vec<Entity> {
        self.resolve_inner(scope, segs, owners, depth, true)
    }

    fn resolve_inner(&self, scope: &Scope, segs: &[String], owners: &[Option<usize>], depth: usize, in_use: bool) -> Vec<Entity> {
        let mut out = Vec::new();
        if segs.is_empty() || depth > 4 {
            return out;
        }
        let mut ent = self.first(scope, &segs[0], owners, depth, in_use);
        // crate root of a binary/test target: fall back to the library root
        out.push(ent.clone());
        for seg in &segs[1..] {
            let mut next = self.step(&ent, seg, owners);
            if next == Entity::Unknown && segs[0] == "crate" && out.len() == 1 {
                let own = self.g.file_mod.get(scope.file).cloned().unwrap_or_default();
                next = self.step(&Entity::Module(own), seg, owners);
            }
            ent = next;
            out.push(ent.clone());
        }
        out
    }

    fn type_of(&self, scope: &Scope, path: &[String], owners: &[Option<usize>]) -> Option<Option<usize>> {
        // Some(Some(def)) = workspace type; Some(None) = known, not in the workspace
        match self.resolve_path(scope, path, owners, 0).last() {
            Some(Entity::Def(t)) => match self.g.defs[*t].raw.kind {
                Kind::Struct | Kind::Enum => Some(Some(*t)),
                _ => None,
            },
            Some(Entity::Unknown) => Some(None),
            _ => None,
        }
    }

    fn resolve_method(&self, scope: &Scope, name: &str, recv: &Recv, owners: &[Option<usize>]) -> (Vec<usize>, Certainty) {
        let known: Option<Option<usize>> = match recv {
            Recv::SelfType => scope.self_type.map(Some),
            Recv::External => Some(None),
            Recv::Typed(path) => self.type_of(scope, path, owners),
            Recv::Ctor(path) => match self.resolve_path(scope, path, owners, 0).last() {
                Some(Entity::Def(m)) => owners[*m].and_then(|t| {
                    let ret = self.g.defs[*m].raw.sig.rsplit_once("->").map(|(_, r)| r.trim().to_string())?;
                    let own = self.g.defs[t].raw.ident.as_ref().map(|s| s.text.clone())?;
                    if ret == "Self" || ret == own { Some(Some(t)) } else { None }
                }),
                _ => None,
            },
            Recv::SelfField(field) => scope.self_type.and_then(|t| {
                let d = &self.g.defs[t];
                let field_type = d.raw.fields.iter().find(|(f, _)| f == field).map(|(_, p)| p.clone())?;
                let type_scope = Scope { file: &d.file, inline: &d.raw.module, self_type: None };
                self.type_of(&type_scope, &field_type, owners)
            }),
            Recv::Unknown => None,
        };
        match known {
            Some(None) => (Vec::new(), Certainty::Exact),
            Some(Some(t)) if self.g.defs[t].raw.kind != Kind::Trait => {
                let members = self.member(t, name, owners);
                if members.len() == 1 {
                    (members, Certainty::Exact)
                } else if members.is_empty() {
                    (Vec::new(), Certainty::Exact)
                } else {
                    (members, Certainty::Ambiguous)
                }
            }
            _ => {
                let cands: Vec<usize> = (0..self.g.defs.len())
                    .filter(|i| {
                        let d = &self.g.defs[*i];
                        d.raw.kind == Kind::Method && d.raw.ident.as_ref().map(|s| s.text.as_str()) == Some(name)
                    })
                    .collect();
                // A unique name match is only "likely"; if the name is also a common std method
                // (`len`, `get`, ...) the receiver is as likely a std type, so call it ambiguous.
                let certainty = if cands.len() == 1 && !COMMON_STD_METHODS.contains(&name) {
                    Certainty::Likely
                } else {
                    Certainty::Ambiguous
                };
                (cands, certainty)
            }
        }
    }
}

