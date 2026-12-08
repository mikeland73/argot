//! Typed pass. Runs inside `rustc` after type checking, on the MIR that `rustc`
//! builds straight from the typed program (`mir_built`: every call, method,
//! operator, macro expansion and bounds/overflow check is already resolved to a
//! definition or an `Assert`, and nothing has been optimised away).
//!
//! Rule 1  typed allowlist           -> `Collector::check_use`, `Collector::check_ty`
//! Rule 2  trap as a computed effect -> `Cx::walk_*`, `Cx::check_no_trap`
//! Rule 3  capability effects        -> `Cx::walk_*` (monomorphising walk, `latent`)
//! Rule 4  sealed labels             -> `Cx::check_specials`
//! Rule 5  par_map capture rule      -> enforced by rustc (`F: Sync`), mapped in cli.rs;
//!                                      shared-state types rejected in `check_ty`
//! Rule 6  invariant privacy         -> `Collector::check_inv_*`

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use rustc_hir::def::DefKind;
use rustc_hir::def_id::{DefId, LocalDefId, LOCAL_CRATE};
use rustc_hir::definitions::DefPathData;
use rustc_middle::mir::visit::{MutatingUseContext, PlaceContext, Visitor};
use rustc_middle::mir::{
    AggregateKind, AssertKind, Body, CastKind, Const as MirConst, ConstOperand, Local, LocalDecl, Location, Operand, Place,
    ProjectionElem, Rvalue, Statement, StatementKind, Terminator, TerminatorKind,
};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, InstanceKind, ShimKind, Ty, TyCtxt, TypeVisitableExt, TypingEnv};
use rustc_span::hygiene::ExpnKind;
use rustc_span::Span;

type GenericArgsRef<'tcx> = ty::GenericArgs<'tcx>;

use crate::allow::{self, Entry};
use crate::lex;

pub fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "")
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diag {
    pub line: usize,
    pub col: usize,
    pub code: String,
    pub rule: String,
    pub hint: String,
}

/// Position of a span in the checked source file: (line, col), both 1-based.
/// Spans produced by macro expansion are mapped to the outermost call site.
fn pos(tcx: TyCtxt<'_>, span: Span) -> (usize, usize) {
    let span = span.source_callsite();
    if span.is_dummy() {
        return (1, 1);
    }
    let loc = tcx.sess.source_map().lookup_char_pos(span.lo());
    if loc.file.cnum != LOCAL_CRATE {
        return (1, 1);
    }
    (loc.line, loc.col.0 + 1)
}

fn byte_range(tcx: TyCtxt<'_>, span: Span) -> Option<(usize, usize)> {
    if span.is_dummy() || span.from_expansion() {
        return None;
    }
    let sm = tcx.sess.source_map();
    let lo = sm.lookup_byte_offset(span.lo());
    let hi = sm.lookup_byte_offset(span.hi());
    if lo.sf.cnum != LOCAL_CRATE || Some(lo.sf.stable_id) != root_file(tcx) || lo.sf.stable_id != hi.sf.stable_id {
        return None;
    }
    Some((lo.pos.0 as usize, hi.pos.0 as usize))
}

/// Offset of a position in the file as it is on disk (rustc's own offsets are
/// into its normalised copy: no byte order mark, `\r\n` as `\n`).
fn disk_offset(tcx: TyCtxt<'_>, span: Span) -> Option<usize> {
    if span.is_dummy() || span.from_expansion() {
        return None;
    }
    let sf = tcx.sess.source_map().lookup_source_file(span.lo());
    if sf.cnum != LOCAL_CRATE || Some(sf.stable_id) != root_file(tcx) {
        return None;
    }
    Some(sf.original_relative_byte_pos(span.lo()).0 as usize)
}

/// The crate root file: the one file the CLI read and the lexical pass checked.
fn root_file(tcx: TyCtxt<'_>) -> Option<rustc_span::StableSourceFileId> {
    let root_span = tcx.source_span(rustc_hir::def_id::CRATE_DEF_ID);
    if root_span.is_dummy() {
        return None;
    }
    Some(tcx.sess.source_map().lookup_source_file(root_span.lo()).stable_id)
}

/// Names of the source files of this crate other than the crate root file.
fn foreign_source_files(tcx: TyCtxt<'_>) -> Vec<String> {
    let sm = tcx.sess.source_map();
    let root = root_file(tcx);
    let mut out: Vec<String> = Vec::new();
    for sf in sm.files().iter() {
        if sf.cnum != LOCAL_CRATE || Some(sf.stable_id) == root {
            continue;
        }
        // Token streams re-parsed from a proc macro's output. The only proc
        // macros a program can reach are argot_macros' (trusted); a definition
        // from any other expansion is rejected by `check_expansion`.
        if matches!(sf.name, rustc_span::FileName::ProcMacroSourceCode(_)) {
            continue;
        }
        out.push(format!("{}", sf.name.prefer_local_unconditionally()));
    }
    if root.is_none() {
        out.push("<no crate root file>".to_string());
    }
    out.sort();
    out.dedup();
    out
}

/// Real definition path, e.g. `alloc::vec::Vec` or `core::iter::traits::iterator::Iterator::next`.
pub fn real_path(tcx: TyCtxt<'_>, def: DefId) -> String {
    let mut s = tcx.crate_name(def.krate).to_string();
    for d in tcx.def_path(def).data {
        s.push_str("::");
        s.push_str(&d.data.to_string());
    }
    s
}

fn type_head(tcx: TyCtxt<'_>, t: Ty<'_>) -> String {
    match t.kind() {
        ty::Adt(a, _) => real_path(tcx, a.did()),
        ty::Bool => "bool".to_string(),
        ty::Char => "char".to_string(),
        ty::Int(_) | ty::Uint(_) => "int".to_string(),
        ty::Float(_) => "float".to_string(),
        ty::Str => "str".to_string(),
        ty::Slice(_) => "slice".to_string(),
        ty::Array(..) => "array".to_string(),
        ty::Tuple(_) => "tuple".to_string(),
        ty::RawPtr(..) => "ptr".to_string(),
        ty::Ref(_, inner, _) => type_head(tcx, *inner),
        _ => "?".to_string(),
    }
}

/// Allowlist key of a definition: `<type head>::<method>` for inherent methods,
/// the real path otherwise (free functions and trait items).
pub fn key_of(tcx: TyCtxt<'_>, def: DefId) -> String {
    if matches!(tcx.def_kind(def), DefKind::AssocFn | DefKind::AssocConst) {
        if let Some(imp) = tcx.inherent_impl_of_assoc(def) {
            let st = tcx.type_of(imp).instantiate_identity().skip_norm_wip();
            return format!("{}::{}", type_head(tcx, st), tcx.item_name(def));
        }
    }
    real_path(tcx, def)
}

/// Agent-facing name of a local definition: `Type.method`, `Type.Trait.method`,
/// `module.name`. `None` for things that are not addressable definitions.
pub fn def_name(tcx: TyCtxt<'_>, def: DefId) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = def;
    loop {
        let key = tcx.def_key(cur);
        match key.disambiguated_data.data {
            DefPathData::CrateRoot => break,
            DefPathData::Impl => {
                let st = tcx.type_of(cur).instantiate_identity().skip_norm_wip();
                let tyname = match st.kind() {
                    ty::Adt(a, _) => tcx.item_name(a.did()).to_string(),
                    _ => format!("{}", st),
                };
                if let Some(tr) = tcx.impl_opt_trait_ref(cur) {
                    parts.push(tcx.item_name(tr.skip_binder().def_id).to_string());
                }
                parts.push(tyname);
            }
            DefPathData::TypeNs(s) | DefPathData::ValueNs(s) => parts.push(s.to_string()),
            _ => return None,
        }
        match tcx.opt_parent(cur) {
            Some(p) => cur = p,
            None => break,
        }
    }
    parts.reverse();
    Some(parts.join("."))
}

pub fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", (h >> 32) as u32 ^ (h as u32))
}

/// Extend a definition's byte range backwards over its attribute and doc lines.
fn extend_over_attrs(src: &str, lo: usize) -> usize {
    let mut start = src[..lo].rfind('\n').map(|i| i + 1).unwrap_or(0);
    // Only whitespace may precede the item on its own line.
    if !src[start..lo].trim().is_empty() {
        return lo;
    }
    loop {
        if start == 0 {
            break;
        }
        let prev_end = start - 1;
        let prev_start = src[..prev_end].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line = src[prev_start..prev_end].trim();
        if line.starts_with("#[") || line.starts_with("///") {
            start = prev_start;
        } else {
            break;
        }
    }
    start
}

/// In test mode (`argot-rs test` compiles with `--test`): was this definition
/// generated by rustc's test harness (the `#[test]` attribute's descriptor
/// constant, the harness `main`)? Only the compiler can produce these spans.
fn harness_generated(tcx: TyCtxt<'_>, def: DefId) -> bool {
    if !tcx.sess.opts.test {
        return false;
    }
    let span = tcx.def_span(def);
    if !span.from_expansion() {
        return false;
    }
    // The harness `main` and its `extern crate test`.
    if matches!(span.ctxt().outer_expn_data().kind, ExpnKind::AstPass(rustc_span::hygiene::AstPass::TestHarness)) {
        return true;
    }
    // The descriptor constant the `#[test]` attribute puts next to the function.
    // The function itself keeps the span the user wrote.
    span.macro_backtrace().any(|d| match d.kind {
        ExpnKind::Macro(rustc_span::hygiene::MacroKind::Attr, name) => {
            name.as_str() == "test" && d.macro_def_id.map_or(false, |m| tcx.crate_name(m.krate).as_str() == "core")
        }
        _ => false,
    })
}

/// The addressable definitions of the program, in source order:
/// (start, end, unique name, kind, def). Two definitions can have the same
/// path-based name (`fn helper` in two blocks of one function, a method in
/// `impl W<A>` and in `impl W<B>`, two `impl From<_> for X`); the second and
/// later ones get a `#n` suffix, so that every record a view or query joins by
/// name refers to exactly one definition.
fn named_defs(tcx: TyCtxt<'_>, src: &str) -> Vec<(usize, usize, String, &'static str, DefId)> {
    let mut rows: Vec<(usize, usize, String, &'static str, DefId)> = Vec::new();
    for def in tcx.hir_crate_items(()).definitions() {
        let kind = match tcx.def_kind(def) {
            DefKind::Fn | DefKind::AssocFn => "fn",
            DefKind::Struct => "struct",
            DefKind::Enum => "enum",
            DefKind::Union => "union",
            DefKind::Const | DefKind::AssocConst => "const",
            DefKind::Trait => "trait",
            DefKind::TyAlias => "type",
            DefKind::Static { .. } => "static",
            _ => continue,
        };
        let Some(name) = def_name(tcx, def.to_def_id()) else { continue };
        if name.contains("__ARGOT_") {
            continue;
        }
        let Some((lo, hi)) = byte_range(tcx, tcx.source_span(def)) else { continue };
        if hi > src.len() || lo > hi {
            continue;
        }
        rows.push((extend_over_attrs(src, lo), hi, name, kind, def.to_def_id()));
    }
    rows.sort_by(|a, b| (a.0, a.1, &a.2, a.3).cmp(&(b.0, b.1, &b.2, b.3)));
    let mut count: HashMap<String, usize> = HashMap::new();
    for row in rows.iter_mut() {
        let n = count.entry(row.2.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            row.2 = format!("{}#{}", row.2, n);
        }
    }
    rows
}

/// `DEF` records: emitted before type checking so that rustc's own errors can
/// be attributed to a definition too.
pub fn emit_defs(tcx: TyCtxt<'_>, src: &str, facts: &mut Vec<String>) -> HashMap<DefId, String> {
    let mut names = HashMap::new();
    for (lo, hi, name, kind, def) in named_defs(tcx, src) {
        let text = &src[lo..hi];
        let line = src[..lo].matches('\n').count() + 1;
        let end_line = src[..hi].matches('\n').count() + 1;
        facts.push(format!("DEF\t{}\t{}\t{}\t{}\t{}\t{}\t{}", name, fnv(text), kind, lo, hi, line, end_line));
        names.insert(def, name);
    }
    names
}

#[derive(Clone, Debug)]
enum Site<'tcx> {
    Assert(&'static str, Span),
    Use(DefId, GenericArgsRef<'tcx>, Span),
    Closure(DefId, GenericArgsRef<'tcx>, Span),
    Indirect(Vec<Ty<'tcx>>, Span),
    /// Use of a local constant (named, associated, inline or anonymous). Its body
    /// runs at compile time, so its traps are not run-time traps, but anything
    /// else its body mentions is charged to the user of the constant.
    Const(DefId, GenericArgsRef<'tcx>, Span),
    /// A value of this type is coerced to a trait object (only the expansion of
    /// an allowlisted std macro can do that: `derive(Debug)` hands each field to
    /// std as `&dyn Debug`). Whoever receives the object can call the type's
    /// trait impls, so they are charged here.
    Unsize(Ty<'tcx>, Span),
}

impl<'tcx> Site<'tcx> {
    fn span(&self) -> Span {
        match self {
            Site::Assert(_, s)
            | Site::Use(_, _, s)
            | Site::Closure(_, _, s)
            | Site::Indirect(_, s)
            | Site::Unsize(_, s)
            | Site::Const(_, _, s) => *s,
        }
    }
}

#[derive(Clone, Debug)]
enum Trace<'tcx> {
    Fn(DefId, GenericArgsRef<'tcx>),
    Closure,
    Unknown,
}

#[derive(Clone, Debug)]
enum Special<'tcx> {
    /// `Secret::map(f)` / `Untrusted::parse(f)`
    Eliminator { parse: bool, target: Trace<'tcx>, span: Span },
    Declassify { policy: Ty<'tcx>, span: Span },
    MintDeclass { policy: Ty<'tcx>, span: Span },
}

#[derive(Default)]
struct BodyInfo<'tcx> {
    sites: Vec<Site<'tcx>>,
    specials: Vec<Special<'tcx>>,
}

#[derive(Default, Clone, Debug)]
pub struct Acc {
    pub effects: BTreeSet<String>,
    pub traps: BTreeSet<String>,
    pub latent: BTreeSet<String>,
    pub recursive: bool,
    /// Something could not be analysed. Fail closed wherever it matters.
    pub opaque: bool,
}

#[derive(Default, Clone)]
struct Marks {
    no_trap: bool,
    parser: bool,
    law: bool,
}

struct Cx<'tcx> {
    tcx: TyCtxt<'tcx>,
    infos: HashMap<DefId, BodyInfo<'tcx>>,
    diags: RefCell<BTreeSet<Diag>>,
    marks: HashMap<DefId, Marks>,
    invariants: HashSet<DefId>,
    main: Option<DefId>,
    /// local ADT -> its impls of non-local traits (every impl whose trait reference
    /// mentions the ADT): (impl, methods, associated types)
    foreign_impls: HashMap<DefId, Vec<ForeignImpl>>,
    /// local ADT -> [has a hand-written Ord/PartialOrd impl, has a hand-written
    /// impl of a `core::fmt` trait]. Derived impls are not hand-written.
    manual: HashMap<DefId, [bool; 2]>,
    summaries: RefCell<HashMap<DefId, Acc>>,
    in_progress: RefCell<HashSet<DefId>>,
    /// Unique agent-facing names (see `named_defs`).
    names: HashMap<DefId, String>,
    /// `#[test]` functions (only when the driver runs in test mode): like `main`,
    /// they are entry points and may call `root()`.
    test_fns: HashSet<DefId>,
}

type Key<'tcx> = (DefId, GenericArgsRef<'tcx>);

#[derive(Clone)]
struct ForeignImpl {
    imp: DefId,
    methods: Vec<DefId>,
    assoc_tys: Vec<DefId>,
}

impl<'tcx> Cx<'tcx> {
    fn diag(&self, span: Span, code: &str, rule: String, hint: String) {
        let (line, col) = pos(self.tcx, span);
        let mut d = self.diags.borrow_mut();
        // One diagnostic per (position, code).
        if d.iter().any(|x| x.line == line && x.col == col && x.code == code) {
            return;
        }
        d.insert(Diag { line, col, code: code.to_string(), rule, hint });
    }

    fn is_argot(&self, def: DefId) -> bool {
        !def.is_local() && self.tcx.crate_name(def.krate).as_str() == "argot_std"
    }

    fn root_of(&self, def: DefId) -> DefId {
        self.tcx.typeck_root_def_id(def)
    }

    fn env_of(&self, def: DefId) -> TypingEnv<'tcx> {
        TypingEnv::post_analysis_no_rigid_aliases(self.tcx, self.root_of(def))
    }

    /// Is `body_def` (or its enclosing fn) inside an `impl` of ADT `adt`?
    fn in_impl_of(&self, body_def: DefId, adt: DefId) -> bool {
        let root = self.root_of(body_def);
        let Some(imp) = self.tcx.impl_of_assoc(root) else { return false };
        match self.tcx.type_of(imp).instantiate_identity().skip_norm_wip().kind() {
            ty::Adt(a, _) => a.did() == adt,
            _ => false,
        }
    }

    fn inst<T>(&self, env: TypingEnv<'tcx>, args: GenericArgsRef<'tcx>, v: T) -> Option<T>
    where
        T: ty::TypeFoldable<TyCtxt<'tcx>>,
    {
        self.tcx.try_instantiate_and_normalize_erasing_regions(args, env, ty::EarlyBinder::bind(self.tcx, v)).ok()
    }

    /// Normalise associated-type projections (`<Tag as Carrier>::Cap`). A field
    /// type or an impl's associated type is written by the user and reaches the
    /// checker unnormalised. What cannot be normalised is returned unchanged; the
    /// callers treat a remaining alias as unknown (fail closed).
    fn norm(&self, env: TypingEnv<'tcx>, t: Ty<'tcx>) -> Ty<'tcx> {
        if !t.has_aliases() || t.has_escaping_bound_vars() {
            return t;
        }
        self.tcx.try_normalize_erasing_regions(env, ty::Unnormalized::new_wip(t)).unwrap_or(t)
    }

    /// Capability types (argot_std type names) reachable from a type, looking
    /// through references, generic arguments and the fields of local types.
    /// Projections that could not be normalised are collected in `unres`.
    fn caps_in_ty(
        &self,
        env: TypingEnv<'tcx>,
        t: Ty<'tcx>,
        out: &mut BTreeSet<String>,
        unres: &mut Vec<Ty<'tcx>>,
        visited: &mut HashSet<Ty<'tcx>>,
    ) {
        let t = self.norm(env, t);
        for t in subtypes(t) {
            match t.kind() {
                ty::Alias(..) => unres.push(t),
                ty::Adt(adt, args) => {
                    let did = adt.did();
                    if self.is_argot(did) {
                        out.insert(self.tcx.item_name(did).to_string());
                    } else if did.is_local() && visited.insert(t) {
                        for f in adt.all_fields() {
                            let fty = self.tcx.type_of(f.did).instantiate(self.tcx, args).skip_norm_wip();
                            self.caps_in_ty(env, fty, out, unres, visited);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Does `t` contain (through generic arguments and fields of local types) a
    /// local type with a hand-written impl of family `fam` (0 = ordering, 1 = fmt)?
    /// A projection that cannot be normalised and has no type parameter (those
    /// are `latent`) counts as one.
    fn manual_reach(&self, env: TypingEnv<'tcx>, t: Ty<'tcx>, fam: usize, visited: &mut HashSet<Ty<'tcx>>) -> bool {
        let t = self.norm(env, t);
        for t in subtypes(t) {
            match t.kind() {
                ty::Alias(..) => {
                    if !t.has_param() {
                        return true;
                    }
                }
                ty::Adt(adt, args) => {
                    let did = adt.did();
                    if did.is_local() && visited.insert(t) {
                        if self.manual.get(&did).map_or(false, |m| m[fam]) {
                            return true;
                        }
                        for f in adt.all_fields() {
                            let fty = self.tcx.type_of(f.did).instantiate(self.tcx, args).skip_norm_wip();
                            if self.manual_reach(env, fty, fam, visited) {
                                return true;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        false
    }

    fn args_reach(&self, env: TypingEnv<'tcx>, a: GenericArgsRef<'tcx>, fam: usize) -> bool {
        let mut visited = HashSet::new();
        a.types().any(|t| self.manual_reach(env, t, fam, &mut visited))
    }

    fn args_have_adt(&self, a: GenericArgsRef<'tcx>, f: &dyn Fn(&str, GenericArgsRef<'tcx>) -> bool) -> bool {
        a.types().any(|t| {
            ty_contains(t, &|t| match t.kind() {
                ty::Adt(adt, aa) if !adt.did().is_local() => f(&real_path(self.tcx, adt.did()), *aa),
                _ => false,
            })
        })
    }

    /// Is `t` a std iterator over a finite, memory-backed or small-integer source,
    /// through adaptors that neither concatenate nor repeat? Only for these is
    /// `Iterator::count` free of an overflow panic (`Range<u128>`,
    /// `RangeInclusive<usize>`, `Chain`, `Flatten` and `Repeat` are not).
    fn finite_iter(&self, t: Ty<'tcx>) -> bool {
        const FINITE: &[&str] = &[
            "core::slice::iter::",
            "core::str::iter::",
            "core::array::iter::",
            "core::option::",
            "core::result::",
            "alloc::vec::",
            "alloc::string::",
            "alloc::collections::",
            "core::iter::sources::empty::",
            "core::iter::sources::once::",
        ];
        match t.kind() {
            ty::Ref(_, inner, _) => self.finite_iter(*inner),
            ty::Adt(adt, args) if !adt.did().is_local() => {
                let p = real_path(self.tcx, adt.did());
                if FINITE.iter().any(|f| p.starts_with(f)) {
                    return true;
                }
                let elem_ok = |incl: bool| match args.types().next().map(|t| *t.kind()) {
                    Some(ty::Uint(u)) => match u.bit_width() {
                        Some(w) => w <= if incl { 16 } else { 32 },
                        None => !incl,
                    },
                    Some(ty::Int(i)) => match i.bit_width() {
                        Some(w) => w <= if incl { 16 } else { 32 },
                        None => !incl,
                    },
                    Some(ty::Char) => true,
                    _ => false,
                };
                if p == "core::ops::range::Range" {
                    return elem_ok(false);
                }
                if p == "core::ops::range::RangeInclusive" {
                    return elem_ok(true);
                }
                let Some(rest) = p.strip_prefix("core::iter::adapters::") else { return false };
                let inner = |i: usize| args.types().nth(i).map_or(false, |t| self.finite_iter(t));
                match rest.split("::").next().unwrap_or("") {
                    "map" | "filter" | "filter_map" | "enumerate" | "peekable" | "skip" | "take" | "skip_while"
                    | "take_while" | "map_while" | "rev" | "copied" | "cloned" | "inspect" | "fuse" | "scan" | "step_by" => inner(0),
                    "zip" => inner(0) && inner(1),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Traps of std iterator methods that depend on the implementing type. The
    /// allowlist labels a trait method once, for every implementor; these are the
    /// implementors whose std code panics where the label says pure.
    fn iterator_traps(&self, key: &str, a: GenericArgsRef<'tcx>, acc: &mut Acc) {
        let range_from = |p: &str| p == "core::ops::range::RangeFrom";
        // `RangeFrom::next/nth` go through `Step::forward`, which panics on overflow.
        let direct = key.starts_with("core::iter::") && self.args_have_adt(a, &|p, _| range_from(p));
        let wrapped = self.args_have_adt(a, &|p, aa| {
            p.starts_with("core::iter::adapters::") && self.args_have_adt(aa, &|p, _| range_from(p))
        });
        if direct || wrapped {
            acc.traps.insert("overflow".to_string());
        }
        if !key.starts_with("core::iter::") {
            return;
        }
        let method = key.rsplit("::").next().unwrap_or("");
        let is_iter = key.starts_with("core::iter::traits::iterator::Iterator::");
        // `count` adds lengths with overflow checks (Chain, Flatten, Peekable, the
        // default) or converts a step count (`Range<u128>`, `RangeInclusive<usize>`).
        if is_iter && method == "count" && !a.types().next().map_or(false, |t| self.finite_iter(t)) {
            acc.traps.insert("overflow".to_string());
        }
        // `Repeat::count` and `Repeat::last` panic ("iterator is infinite").
        if is_iter
            && matches!(method, "count" | "last")
            && self.args_have_adt(a, &|p, _| p.starts_with("core::iter::sources::repeat::"))
        {
            acc.traps.insert("panic".to_string());
        }
        // `Enumerate::nth` adds the skipped distance to its counter with an
        // overflow check; `skip`, `step_by` and `nth_back` reach it.
        if matches!(method, "nth" | "nth_back" | "skip" | "step_by")
            && self.args_have_adt(a, &|p, _| p.starts_with("core::iter::adapters::enumerate::"))
        {
            acc.traps.insert("overflow".to_string());
        }
    }

    /// Traps of a std item that depend on user code std calls back into in a way
    /// the callee's own body does not show: std panics when a hand-written
    /// `fmt` returns `Err` to `format!`/`to_string`, and sorting / ordered
    /// collections may panic when a hand-written ordering is not a total order.
    fn conditional_traps(&self, env: TypingEnv<'tcx>, key: &str, e: &Entry, a: GenericArgsRef<'tcx>, acc: &mut Acc) {
        for t in e.traps {
            match *t {
                "?fmt" => {
                    if self.args_reach(env, a, 1) {
                        acc.traps.insert("fmt".to_string());
                    }
                }
                "?ord" => {
                    if self.args_reach(env, a, 0) {
                        acc.traps.insert("ord".to_string());
                    }
                }
                t => {
                    acc.traps.insert(t.to_string());
                }
            }
        }
        self.iterator_traps(key, a, acc);
        let ordered = a.types().any(|t| {
            ty_contains(t, &|t| match t.kind() {
                ty::Adt(adt, _) if !adt.did().is_local() => allow::ord_sensitive_type(&real_path(self.tcx, adt.did())),
                _ => false,
            })
        });
        if ordered && self.args_reach(env, a, 0) {
            acc.traps.insert("ord".to_string());
        }
    }

    fn lookup(&self, def: DefId) -> Option<Entry> {
        let key = key_of(self.tcx, def);
        // Macro-internal helpers are pure; `check_use` has already rejected any use
        // of them outside an allowlisted macro expansion.
        allow::lookup(&key).or_else(|| {
            allow::macro_internal(&key).then_some(Entry { traps: allow::macro_internal_traps(&key), effect: None })
        })
    }

    // ------------------------------------------------------------ rules 2, 3

    fn walk_body(
        &self,
        env: TypingEnv<'tcx>,
        def: DefId,
        args: GenericArgsRef<'tcx>,
        stack: &mut Vec<Key<'tcx>>,
        seen: &mut HashSet<Key<'tcx>>,
        acc: &mut Acc,
    ) {
        if stack.contains(&(def, args)) {
            acc.recursive = true;
            return;
        }
        if stack.len() > 48 {
            acc.recursive = true;
            acc.opaque = true;
            return;
        }
        if !seen.insert((def, args)) {
            return;
        }
        let Some(info) = self.infos.get(&def) else {
            acc.opaque = true;
            return;
        };
        stack.push((def, args));
        for site in &info.sites {
            self.walk_site(env, args, site, stack, seen, acc);
        }
        stack.pop();
    }

    fn walk_site(
        &self,
        env: TypingEnv<'tcx>,
        args: GenericArgsRef<'tcx>,
        site: &Site<'tcx>,
        stack: &mut Vec<Key<'tcx>>,
        seen: &mut HashSet<Key<'tcx>>,
        acc: &mut Acc,
    ) {
        match site {
            Site::Assert(kind, _) => {
                acc.traps.insert(kind.to_string());
            }
            Site::Closure(d, a, _) => match self.inst(env, args, *a) {
                Some(a2) => self.walk_body(env, *d, a2, stack, seen, acc),
                None => acc.opaque = true,
            },
            Site::Indirect(tys, _) => {
                // A function pointer cannot capture and there are no globals:
                // calling one adds only the capabilities in its arguments.
                acc.traps.insert("fnptr".to_string());
                for t in tys {
                    match self.inst(env, args, *t) {
                        Some(t2) => self.indirect_arg(env, t2, acc),
                        None => acc.opaque = true,
                    }
                }
            }
            Site::Unsize(t, _) => match self.inst(env, args, *t) {
                Some(t2) => self.active_tys(env, vec![t2], stack, seen, acc),
                None => acc.opaque = true,
            },
            Site::Use(d, a, _) => match self.inst(env, args, *a) {
                Some(a2) => self.walk_use(env, *d, a2, stack, seen, acc),
                None => acc.opaque = true,
            },
            Site::Const(d, a, _) => match self.inst(env, args, *a) {
                Some(a2) => {
                    // Own accumulator and own `seen`: the traps of a constant's body
                    // are compile-time errors, and must not mask a later run-time
                    // visit of the same function.
                    let mut sub = Acc::default();
                    self.walk_const(env, *d, a2, stack, &mut sub);
                    acc.effects.extend(sub.effects);
                    acc.latent.extend(sub.latent);
                    acc.opaque |= sub.opaque;
                }
                None => acc.opaque = true,
            },
        }
    }

    fn walk_const(&self, env: TypingEnv<'tcx>, d: DefId, a: GenericArgsRef<'tcx>, stack: &mut Vec<Key<'tcx>>, acc: &mut Acc) {
        let tcx = self.tcx;
        let mut seen = HashSet::new();
        let (td, ta) = if tcx.trait_of_assoc(d).is_some() {
            match Instance::try_resolve(tcx, env, d, a) {
                Ok(Some(inst)) => match inst.def {
                    InstanceKind::Item(x) => (x, inst.args),
                    _ => {
                        acc.opaque = true;
                        return;
                    }
                },
                Ok(None) => {
                    let mut any = false;
                    for t in a.types().flat_map(subtypes) {
                        if let ty::Param(p) = t.kind() {
                            acc.latent.insert(p.name.to_string());
                            any = true;
                        }
                    }
                    if !any {
                        acc.opaque = true;
                    }
                    return;
                }
                Err(_) => {
                    acc.opaque = true;
                    return;
                }
            }
        } else {
            (d, a)
        };
        if td.is_local() {
            self.walk_body(env, td, ta, stack, &mut seen, acc);
        } else if !matches!(tcx.crate_name(td.krate).as_str(), "core" | "alloc") {
            acc.opaque = true;
        }
    }

    fn indirect_arg(&self, env: TypingEnv<'tcx>, t: Ty<'tcx>, acc: &mut Acc) {
        let mut caps = BTreeSet::new();
        let mut unres = Vec::new();
        self.caps_in_ty(env, t, &mut caps, &mut unres, &mut HashSet::new());
        for c in caps {
            for e in allow::effects_of_cap(&c) {
                acc.effects.insert(e.to_string());
            }
        }
        for t in subtypes(t) {
            if let ty::Param(p) = t.kind() {
                acc.latent.insert(p.name.to_string());
            }
        }
        // A field whose type is a projection the checker could not resolve may
        // hold any capability: latent in its type parameters, else unknown.
        for u in unres {
            let mut any = false;
            for t in subtypes(u) {
                if let ty::Param(p) = t.kind() {
                    acc.latent.insert(p.name.to_string());
                    any = true;
                }
            }
            if !any {
                acc.opaque = true;
            }
        }
    }

    fn walk_use(
        &self,
        env: TypingEnv<'tcx>,
        d: DefId,
        a: GenericArgsRef<'tcx>,
        stack: &mut Vec<Key<'tcx>>,
        seen: &mut HashSet<Key<'tcx>>,
        acc: &mut Acc,
    ) {
        let tcx = self.tcx;
        if matches!(tcx.def_kind(d), DefKind::Ctor(..)) {
            return;
        }
        if !d.is_local() {
            match self.lookup(d) {
                Some(e) => {
                    self.conditional_traps(env, &key_of(tcx, d), &e, a, acc);
                    if let Some(eff) = e.effect {
                        if eff == "declassify" {
                            acc.effects.insert(format!("declassify({})", a.type_at(1)));
                        } else {
                            acc.effects.insert(eff.to_string());
                        }
                    }
                }
                None => acc.opaque = true,
            }
        }
        let (td, ta) = if tcx.trait_of_assoc(d).is_some() {
            match Instance::try_resolve(tcx, env, d, a) {
                Ok(Some(inst)) => match inst.def {
                    InstanceKind::Item(x) => (x, inst.args),
                    InstanceKind::Shim(ShimKind::Reify(x, _)) => (x, inst.args),
                    InstanceKind::Shim(ShimKind::ClosureOnce { .. }) => {
                        match a.type_at(0).kind() {
                            ty::Closure(cd, ca) => self.walk_body(env, *cd, *ca, stack, seen, acc),
                            _ => acc.opaque = true,
                        }
                        return;
                    }
                    InstanceKind::Shim(ShimKind::FnPtr(..)) => {
                        acc.traps.insert("fnptr".to_string());
                        for t in a.types().skip(1) {
                            self.indirect_arg(env, t, acc);
                        }
                        return;
                    }
                    InstanceKind::Shim(ShimKind::Clone(..)) => {
                        self.active_args(env, a, stack, seen, acc);
                        return;
                    }
                    _ => {
                        acc.opaque = true;
                        return;
                    }
                },
                Ok(None) => {
                    // Too generic to resolve: a latent effect of the type parameter.
                    let mut any = false;
                    for t in subtypes(a.type_at(0)) {
                        if let ty::Param(p) = t.kind() {
                            acc.latent.insert(p.name.to_string());
                            any = true;
                        }
                    }
                    if !any {
                        acc.opaque = true;
                    }
                    return;
                }
                Err(_) => {
                    acc.opaque = true;
                    return;
                }
            }
        } else {
            (d, a)
        };
        if td.is_local() {
            self.walk_body(env, td, ta, stack, seen, acc);
        } else {
            self.active_args(env, ta, stack, seen, acc);
        }
    }

    /// A call into std/argot_std code instantiated with `args`. Trusted code can
    /// call back into the program only through trait impls of the types it can
    /// reach from its type arguments: the arguments themselves, closure and fn
    /// signatures, and associated types of impls. Type parameters become `latent`;
    /// for each reachable local type, its impls of non-local traits are walked
    /// (instantiated exactly when the impl has the simple shape `impl<..> Tr for
    /// Adt<params>`, otherwise through a summary that must not be latent).
    /// Closures and fn items themselves were already charged where they were written.
    fn active_args(
        &self,
        env: TypingEnv<'tcx>,
        args: GenericArgsRef<'tcx>,
        stack: &mut Vec<Key<'tcx>>,
        seen: &mut HashSet<Key<'tcx>>,
        acc: &mut Acc,
    ) {
        self.active_tys(env, args.types().collect(), stack, seen, acc)
    }

    /// The same for a list of types. Fails closed on what trusted code could
    /// call without the checker seeing the target: a function pointer is charged
    /// like an indirect call, and a trait object, a `fmt::Arguments` or a
    /// projection that cannot be normalised is `opaque`.
    fn active_tys(
        &self,
        env: TypingEnv<'tcx>,
        mut work: Vec<Ty<'tcx>>,
        stack: &mut Vec<Key<'tcx>>,
        seen: &mut HashSet<Key<'tcx>>,
        acc: &mut Acc,
    ) {
        let tcx = self.tcx;
        let mut done: HashSet<Ty<'tcx>> = HashSet::new();
        while let Some(top) = work.pop() {
            // Associated types of impls and fn outputs arrive as written.
            let top = self.norm(env, top);
            let mut w = top.walk();
            while let Some(arg) = w.next() {
                let Some(t) = arg.as_type() else { continue };
                if !done.insert(t) {
                    w.skip_current_subtree();
                    continue;
                }
                match t.kind() {
                    ty::Param(p) => {
                        acc.latent.insert(p.name.to_string());
                    }
                    ty::Alias(..) => {
                        // With a type parameter inside it is latent (the walk reaches
                        // the parameter); otherwise nothing is known about it.
                        if !t.has_param() {
                            acc.opaque = true;
                        }
                    }
                    ty::Dynamic(..) => acc.opaque = true,
                    ty::FnPtr(sig, _) => {
                        // std may call the pointer: the same charge as an indirect call.
                        acc.traps.insert("fnptr".to_string());
                        for i in sig.skip_binder().inputs() {
                            self.indirect_arg(env, *i, acc);
                        }
                    }
                    ty::Closure(_, ca) => {
                        // The closure's body was charged where it was written. Its
                        // signature and captures are types std can reach; the
                        // signature is encoded as a fn-pointer type, which must not
                        // be mistaken for a function pointer value.
                        let c = ca.as_closure();
                        let sig = c.sig().skip_binder();
                        work.extend(sig.inputs_and_output.iter());
                        work.extend(c.upvar_tys().iter());
                        w.skip_current_subtree();
                    }
                    ty::FnDef(d, a) => {
                        let a = tcx.instantiate_bound_regions_with_erased(*a);
                        let sig = tcx.fn_sig(*d).instantiate(tcx, a).skip_norm_wip().skip_binder();
                        work.push(sig.output());
                    }
                    ty::Adt(adt, _) if !adt.did().is_local() => {
                        // A bundle of type-erased fmt impls.
                        if real_path(tcx, adt.did()) == "core::fmt::Arguments" {
                            acc.opaque = true;
                        }
                    }
                    ty::Adt(adt, cargs) => {
                        let Some(impls) = self.foreign_impls.get(&adt.did()) else { continue };
                        for fi in impls {
                            match self.impl_args(fi.imp, adt.did(), *cargs) {
                                Some(sargs) => {
                                    for m in &fi.methods {
                                        if tcx.generics_of(*m).own_params.is_empty() {
                                            self.walk_body(env, *m, sargs, stack, seen, acc);
                                        } else {
                                            self.merge_summary(*m, acc);
                                        }
                                    }
                                    for at in &fi.assoc_tys {
                                        work.push(tcx.type_of(*at).instantiate(tcx, sargs).skip_norm_wip());
                                    }
                                }
                                None => {
                                    for m in &fi.methods {
                                        self.merge_summary(*m, acc);
                                    }
                                    for at in &fi.assoc_tys {
                                        let aty = tcx.type_of(*at).instantiate_identity().skip_norm_wip();
                                        if aty.has_param() {
                                            acc.opaque = true;
                                        } else {
                                            work.push(aty);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Generic arguments of `imp` at the concrete type `Adt<cargs>`, when the impl
    /// has the shape `impl<P..> Trait for Adt<P..>` with every impl parameter
    /// appearing as a direct argument of the self type.
    fn impl_args(&self, imp: DefId, adt: DefId, cargs: GenericArgsRef<'tcx>) -> Option<GenericArgsRef<'tcx>> {
        let tcx = self.tcx;
        let self_ty = tcx.type_of(imp).instantiate_identity().skip_norm_wip();
        let ty::Adt(a2, iargs) = self_ty.kind() else { return None };
        if a2.did() != adt {
            return None;
        }
        let n = tcx.generics_of(imp).count();
        let mut sigma: Vec<Option<ty::GenericArg<'tcx>>> = vec![None; n];
        for (ia, ca) in iargs.iter().zip(cargs.iter()) {
            match ia.as_type().map(|t| *t.kind()) {
                Some(ty::Param(p)) => {
                    let slot = sigma.get_mut(p.index as usize)?;
                    if slot.is_some() {
                        return None;
                    }
                    *slot = Some(ca);
                }
                _ => {
                    if ia != ca {
                        return None;
                    }
                }
            }
        }
        let all: Option<Vec<ty::GenericArg<'tcx>>> = sigma.into_iter().collect();
        Some(tcx.mk_args(&all?))
    }

    /// Fallback for impl methods that cannot be instantiated exactly.
    fn merge_summary(&self, m: DefId, acc: &mut Acc) {
        let s = self.summary(m);
        acc.effects.extend(s.effects.iter().cloned());
        acc.traps.extend(s.traps.iter().cloned());
        acc.recursive |= s.recursive;
        acc.opaque |= s.opaque || !s.latent.is_empty();
    }

    fn summary(&self, def: DefId) -> Acc {
        if let Some(s) = self.summaries.borrow().get(&def) {
            return s.clone();
        }
        if !self.in_progress.borrow_mut().insert(def) {
            // Re-entered while still being computed: the result so far is only a
            // lower bound. Fail closed instead of returning (and caching, in the
            // caller's summary) an empty effect set.
            return Acc { recursive: true, opaque: true, ..Acc::default() };
        }
        let mut acc = Acc::default();
        let env = self.env_of(def);
        let args = ty::GenericArgs::identity_for_item(self.tcx, def);
        self.walk_body(env, def, args, &mut Vec::new(), &mut HashSet::new(), &mut acc);
        self.in_progress.borrow_mut().remove(&def);
        self.summaries.borrow_mut().insert(def, acc.clone());
        acc
    }

    /// Flattened sites of a body, closures included, instantiated with `args`.
    fn flat_sites(
        &self,
        env: TypingEnv<'tcx>,
        def: DefId,
        args: GenericArgsRef<'tcx>,
        out: &mut Vec<(Site<'tcx>, GenericArgsRef<'tcx>)>,
        depth: usize,
    ) {
        let Some(info) = self.infos.get(&def) else { return };
        for s in &info.sites {
            match s {
                Site::Closure(d, a, _) if depth < 16 => {
                    if let Some(a2) = self.inst(env, args, *a) {
                        self.flat_sites(env, *d, a2, out, depth + 1);
                    } else {
                        out.push((s.clone(), args));
                    }
                }
                _ => out.push((s.clone(), args)),
            }
        }
    }

    /// Rule 2: `#[no_trap]` (and `#[parser]`) is an obligation, discharged
    /// syntactically: no trapping operation, no call that may trap, no recursion,
    /// nothing latent.
    fn check_no_trap(&self, def: DefId, what: &str) {
        let env = self.env_of(def);
        let args = ty::GenericArgs::identity_for_item(self.tcx, def);
        let mut sites = Vec::new();
        self.flat_sites(env, def, args, &mut sites, 0);
        for (site, sargs) in sites {
            let mut acc = Acc::default();
            let mut stack = vec![(def, args)];
            self.walk_site(env, sargs, &site, &mut stack, &mut HashSet::new(), &mut acc);
            let span = site.span();
            match &site {
                Site::Assert(kind, _) => {
                    let (rule, hint) = allow::trap_rule(kind);
                    self.diag(span, "NOTRAP001", format!("`#[{}]` function may trap here: {} (rule 2)", what, rule), hint.to_string());
                }
                Site::Indirect(..) => self.diag(
                    span,
                    "NOTRAP003",
                    format!("`#[{}]` function calls through a function pointer, whose target is unknown here (rule 2)", what),
                    "call a named function, or drop the attribute".to_string(),
                ),
                Site::Use(..) | Site::Closure(..) | Site::Const(..) | Site::Unsize(..) => {
                    let name = match &site {
                        Site::Use(d, _, _) | Site::Closure(d, _, _) | Site::Const(d, _, _) => self.tcx.def_path_str(*d),
                        _ => "the impls of a value passed to std as a trait object".to_string(),
                    };
                    if acc.recursive {
                        self.diag(
                            span,
                            "NOTRAP002",
                            format!("`#[{}]` function reaches recursion through `{}`; recursion can exhaust the stack (rule 2)", what, name),
                            "rewrite as a loop with an explicit Vec as the stack".to_string(),
                        );
                    }
                    if !acc.traps.is_empty() {
                        let kinds: Vec<&str> = acc.traps.iter().map(|s| s.as_str()).collect();
                        let hint = allow::trap_rule(kinds[0]).1;
                        self.diag(
                            span,
                            "NOTRAP001",
                            format!("`#[{}]` function calls `{}`, which may trap: {} (rule 2)", what, name, kinds.join(",")),
                            hint.to_string(),
                        );
                    }
                    if acc.effects.contains("proc.exit") {
                        self.diag(
                            span,
                            "NOTRAP004",
                            format!(
                                "`#[{}]` function reaches `{}`, which chooses the exit status of the program; how the program ends is decided outside trap-free code (rule 2)",
                                what, name
                            ),
                            "return a value (bool, Option, Result) and let the caller, up to `main`, turn it into a `Status`".to_string(),
                        );
                    }
                    if !acc.latent.is_empty() || acc.opaque {
                        let l: Vec<&str> = acc.latent.iter().map(|s| s.as_str()).collect();
                        self.diag(
                            span,
                            "NOTRAP003",
                            format!(
                                "`#[{}]` function calls `{}`, whose behaviour depends on code the checker cannot see here{} (rule 2)",
                                what,
                                name,
                                if l.is_empty() { String::new() } else { format!(": latent({})", l.join(",")) }
                            ),
                            "use concrete types in a no_trap function".to_string(),
                        );
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- rule 4

    fn check_specials(&self, facts: &mut Vec<String>) {
        let mut defs: Vec<&DefId> = self.infos.keys().collect();
        defs.sort_by_key(|d| pos(self.tcx, self.tcx.def_span(**d)));
        for def in defs {
            let info = &self.infos[def];
            let env = self.env_of(*def);
            let id_args = ty::GenericArgs::identity_for_item(self.tcx, *def);
            for sp in &info.specials {
                match sp {
                    Special::Declassify { policy, span } => {
                        let (l, c) = pos(self.tcx, *span);
                        facts.push(format!("DECLASSIFY\t{}\t{}\t{}", policy, l, c));
                    }
                    Special::MintDeclass { policy, span } => {
                        let (l, c) = pos(self.tcx, *span);
                        facts.push(format!("MINT\t{}\t{}\t{}", policy, l, c));
                    }
                    Special::Eliminator { parse, target, span } => {
                        let (what, code) = if *parse { ("Untrusted::parse", "SEC004") } else { ("Secret::map", "SEC001") };
                        match target {
                            Trace::Fn(fd, fa) => {
                                let name = self.tcx.def_path_str(*fd);
                                if *parse {
                                    let is_parser = self.marks.get(fd).map_or(false, |m| m.parser);
                                    if !is_parser {
                                        self.diag(
                                            *span,
                                            "SEC004",
                                            format!("`Untrusted::parse` takes a `#[parser]` function; `{}` is not one (rule 4)", name),
                                            format!("add #[parser] to `{}` (it must then be trap-free) or pass an existing parser", name),
                                        );
                                    } else {
                                        let (l, c) = pos(self.tcx, *span);
                                        let pname = self.names.get(fd).cloned().or_else(|| def_name(self.tcx, *fd)).unwrap_or(name.clone());
                                        facts.push(format!("PARSESITE\t{}\t{}\t{}", pname, l, c));
                                    }
                                }
                                let mut acc = Acc::default();
                                match self.inst(env, id_args, *fa) {
                                    Some(fa2) => self.walk_use(env, *fd, fa2, &mut Vec::new(), &mut HashSet::new(), &mut acc),
                                    None => acc.opaque = true,
                                }
                                let mut why: Vec<String> = Vec::new();
                                if !acc.traps.is_empty() {
                                    why.push(format!("may trap: {}", acc.traps.iter().cloned().collect::<Vec<_>>().join(",")));
                                }
                                if !acc.effects.is_empty() {
                                    why.push(format!("has effects: {}", acc.effects.iter().cloned().collect::<Vec<_>>().join(",")));
                                }
                                if acc.recursive {
                                    why.push("is recursive".to_string());
                                }
                                if !acc.latent.is_empty() || acc.opaque {
                                    why.push("depends on code the checker cannot resolve".to_string());
                                }
                                if !why.is_empty() {
                                    self.diag(
                                        *span,
                                        code,
                                        format!(
                                            "the function passed to `{}` must be effect-free and trap-free; `{}` {} (rule 4)",
                                            what,
                                            name,
                                            why.join("; ")
                                        ),
                                        "use get/checked_*/saturating_* inside it and take no capabilities".to_string(),
                                    );
                                }
                            }
                            Trace::Closure => self.diag(
                                *span,
                                code,
                                format!("`{}` takes a named function, not a closure (rule 4)", what),
                                if *parse {
                                    "write a top-level `#[parser] fn name(b: &[u8]) -> Option<T>` and pass its name".to_string()
                                } else {
                                    "write a top-level trap-free `fn name(x: &T) -> U` and pass its name".to_string()
                                },
                            ),
                            Trace::Unknown => self.diag(
                                *span,
                                code,
                                format!("the argument of `{}` must be the name of a function, written at the call (rule 4)", what),
                                "pass the function by name; do not route it through a variable or parameter".to_string(),
                            ),
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------ per-body pass

struct Collector<'a, 'tcx> {
    cx: &'a Cx<'tcx>,
    body: &'a Body<'tcx>,
    def: DefId,
    info: BodyInfo<'tcx>,
    /// local -> (number of assignments, the rvalue if assigned by a statement)
    assigns: HashMap<Local, (usize, Option<&'a Rvalue<'tcx>>)>,
    /// Locals whose address is taken anywhere in the body. Such a local can be
    /// rewritten through the reference, so `trace` does not look through it.
    borrowed: HashSet<Local>,
    /// The operand that is the callee of the call terminator being visited.
    callee: Option<*const ConstOperand<'tcx>>,
}

/// All types inside `t`, without descending into closure and fn-item types (their
/// generic arguments encode signatures and captures, which are checked where the
/// closure is written).
fn subtypes<'tcx>(t: Ty<'tcx>) -> Vec<Ty<'tcx>> {
    let mut out = Vec::new();
    let mut w = t.walk();
    while let Some(arg) = w.next() {
        if let Some(t) = arg.as_type() {
            out.push(t);
            if matches!(t.kind(), ty::Closure(..) | ty::FnDef(..) | ty::CoroutineClosure(..) | ty::Coroutine(..)) {
                w.skip_current_subtree();
            }
        }
    }
    out
}

fn ty_contains<'tcx>(t: Ty<'tcx>, f: &dyn Fn(Ty<'tcx>) -> bool) -> bool {
    subtypes(t).into_iter().any(|t| f(t))
}

fn is_fmt_arguments<'tcx>(tcx: TyCtxt<'tcx>, t: Ty<'tcx>) -> bool {
    matches!(t.kind(), ty::Adt(a, _) if !a.did().is_local() && real_path(tcx, a.did()) == "core::fmt::Arguments")
}

fn is_fn_like(t: Ty<'_>) -> bool {
    matches!(t.kind(), ty::FnPtr(..) | ty::FnDef(..) | ty::Closure(..) | ty::CoroutineClosure(..) | ty::Coroutine(..))
}

impl<'a, 'tcx> Collector<'a, 'tcx> {
    fn check_span(&self, span: Span) {
        check_expansion(self.cx, span);
    }

    fn trace(&self, op: &Operand<'tcx>, depth: usize) -> Trace<'tcx> {
        if depth > 8 {
            return Trace::Unknown;
        }
        match op {
            Operand::Constant(c) => match c.const_.ty().kind() {
                ty::FnDef(d, a) => Trace::Fn(*d, self.cx.tcx.instantiate_bound_regions_with_erased(*a)),
                _ => Trace::Unknown,
            },
            Operand::Copy(p) | Operand::Move(p) => {
                if !p.projection.is_empty() || self.borrowed.contains(&p.local) {
                    return Trace::Unknown;
                }
                match self.assigns.get(&p.local) {
                    Some((1, Some(rv))) => match rv {
                        Rvalue::Use(op2, ..) => self.trace(op2, depth + 1),
                        Rvalue::Cast(CastKind::PointerCoercion(PointerCoercion::ReifyFnPointer(_), _), op2, _) => {
                            self.trace(op2, depth + 1)
                        }
                        Rvalue::Cast(CastKind::PointerCoercion(PointerCoercion::ClosureFnPointer(_), _), _, _) => {
                            Trace::Closure
                        }
                        _ => Trace::Unknown,
                    },
                    _ => Trace::Unknown,
                }
            }
            _ => Trace::Unknown,
        }
    }

    fn check_inv_construct(&self, adt: DefId, span: Span) {
        if self.cx.invariants.contains(&adt) && !self.cx.in_impl_of(self.def, adt) {
            let name = self.cx.tcx.item_name(adt);
            self.cx.diag(
                span,
                "INV001",
                format!("`{}` has an #[invariant]; it may be constructed only inside `impl {}` (rule 6)", name, name),
                format!("call a constructor such as `{}::new(..)`", name),
            );
        }
    }

    /// A compiler temporary that holds the fake raw pointer of an index bounds
    /// check (`PtrMetadata(&raw const (fake) *slice)`): it is assigned at least
    /// once, and only ever by that rvalue, so no user code can name or use it.
    fn is_bounds_check_temp(&self, local: Local) -> bool {
        use rustc_middle::mir::RawPtrKind;
        if self.body.local_kind(local) != rustc_middle::mir::LocalKind::Temp
            || self.body.local_decls[local].is_user_variable()
        {
            return false;
        }
        let mut seen = false;
        for bb in self.body.basic_blocks.iter() {
            for st in &bb.statements {
                if let StatementKind::Assign(b) = &st.kind {
                    if b.0.local == local {
                        if b.0.projection.is_empty()
                            && matches!(b.1, Rvalue::RawPtr(RawPtrKind::FakeForPtrMetadata, _))
                        {
                            seen = true;
                        } else {
                            return false;
                        }
                    }
                }
            }
            // a call or other terminator that writes the local disqualifies it
            if let TerminatorKind::Call { destination, .. } = &bb.terminator.kind {
                if destination.local == local {
                    return false;
                }
            }
        }
        seen
    }

    /// Rule 1 for types: every type that appears in a body must be built from
    /// allowlisted type constructors.
    fn check_ty(&self, t: Ty<'tcx>, span: Span) {
        check_ty(self.cx, t, span);
    }

    /// Rule 1 for items: every function, method, operator impl or constructor
    /// that the body mentions.
    fn check_use(&mut self, d: DefId, a: GenericArgsRef<'tcx>, span: Span) {
        let cx = self.cx;
        let tcx = cx.tcx;
        // The concrete generic arguments are part of the use: a banned type must
        // not reach generic code (local or std) as a type argument.
        check_args(cx, a, span);
        if d.is_local() {
            // Inside a local generic function a function pointer is just a `T`; the
            // address guard below cannot see it there, so it is applied here.
            if a.types().any(|t| ty_contains(t, &|t| matches!(t.kind(), ty::FnPtr(..) | ty::RawPtr(..)))) {
                cx.diag(
                    span,
                    "STD001",
                    format!(
                        "a function pointer is a generic argument of `{}`; generic code could format or compare it and expose an address (rule 1)",
                        tcx.def_path_str(d)
                    ),
                    "pass the function by name as an `impl Fn` argument, or call the pointer directly".to_string(),
                );
            }
            // `write!(x, ..)` calls whatever `x.write_fmt` is. A local generic
            // method would receive the `fmt::Arguments` as a plain `T`.
            if a.types().any(|t| ty_contains(t, &|t| is_fmt_arguments(tcx, t))) {
                cx.diag(
                    span,
                    "STD001",
                    format!(
                        "a `fmt::Arguments` is a generic argument of `{}`; it is a type-erased bundle of fmt impls (rules 1, 3)",
                        tcx.def_path_str(d)
                    ),
                    "format to a String with format!(..) and pass that".to_string(),
                );
            }
            return;
        }
        if matches!(tcx.def_kind(d), DefKind::Ctor(..)) {
            // Constructors of std enums/structs (Some, Ok, ...): the type must be allowlisted.
            let parent = tcx.parent(d);
            let adt = if matches!(tcx.def_kind(parent), DefKind::Variant) { tcx.parent(parent) } else { parent };
            if !cx.is_argot(adt) && !allow::type_allowed(&real_path(tcx, adt)) {
                cx.diag(
                    span,
                    "STD001",
                    format!("type `{}` is not on the std allowlist (rule 1)", tcx.def_path_str(adt)),
                    "allowed data types: Vec, String, Option, Result, BTreeMap, BTreeSet, VecDeque, Box, tuples, arrays".to_string(),
                );
            }
            return;
        }
        let key = key_of(tcx, d);
        // A function pointer may not be a generic argument of any std or argot_std
        // item, whether a trait method, an inherent method or a free function:
        // generic trusted code can call it (`Option::map(f)`: the effects and
        // traps of the target would be charged to nobody), compare or sort it
        // (`slice::sort`, `slice::contains`) or format it (`Result::unwrap`), and
        // the last three expose an address.
        {
            let fn_trait = tcx.trait_of_assoc(d).map_or(false, |t| {
                let p = real_path(tcx, t);
                p.starts_with("core::ops::function::") || p == "core::clone::Clone" || p.starts_with("core::convert::")
            });
            if !fn_trait && a.types().any(|t| ty_contains(t, &|t| matches!(t.kind(), ty::FnPtr(..) | ty::RawPtr(..)))) {
                cx.diag(
                    span,
                    "STD001",
                    format!(
                        "a function pointer is a generic argument of `{}`: std could call it unseen, or compare or format it and expose an address (rules 1, 3)",
                        tcx.def_path_str(d)
                    ),
                    "function pointers may only be called directly or passed on; wrap the call in a closure (`|x| f(x)`)".to_string(),
                );
            }
        }
        // Helper items that only the expansion of an allowlisted std macro may mention.
        if in_std_macro(cx, span) && allow::macro_internal(&key) {
            return;
        }
        match allow::lookup(&key) {
            Some(_) => {}
            None => {
                let shown = tcx.def_path_str(d);
                if let Some((code, rule, hint)) = allow::banned(&key) {
                    cx.diag(span, code, format!("`{}`: {}", shown, rule), hint.to_string());
                } else {
                    let near = allow::nearest(&key);
                    cx.diag(
                        span,
                        "STD001",
                        format!("`{}` is not on the std allowlist (rule 1); nearest allowed item: `{}`", shown, near),
                        format!("key `{}`; list allowed items with: argot-rs std <prefix>", key),
                    );
                }
            }
        }
    }
}

/// Is this span inside the expansion of an allowlisted std macro (`vec!`, `format!`, ...)?
fn in_std_macro(cx: &Cx<'_>, span: Span) -> bool {
    if !span.from_expansion() {
        return false;
    }
    let Some(data) = span.macro_backtrace().last() else { return false };
    let ExpnKind::Macro(..) = data.kind else { return false };
    data.macro_def_id.map_or(false, |d| {
        let name = cx.tcx.item_name(d);
        matches!(cx.tcx.crate_name(d.krate).as_str(), "core" | "std" | "alloc")
            && (lex::ALLOWED_MACROS.contains(&name.as_str()) || lex::ALLOWED_DERIVES.contains(&name.as_str()))
    })
}

/// Rule 1 for the generic arguments of a use.
fn check_args<'tcx>(cx: &Cx<'tcx>, a: GenericArgsRef<'tcx>, span: Span) {
    for t in a.types() {
        check_ty(cx, t, span);
        for t in subtypes(t) {
            if let ty::FnDef(d, fa) = t.kind() {
                if cx.is_argot(*d) {
                    cx.diag(
                        span,
                        argot_value_code(cx, *d),
                        format!(
                            "`{}` is passed as a value; argot_std functions may only be called directly (rules 3, 4)",
                            cx.tcx.def_path_str(*d)
                        ),
                        "call it at the place of use, with its arguments written there".to_string(),
                    );
                }
                // The function item's own generic arguments are types too.
                for t2 in fa.skip_binder().types() {
                    check_ty(cx, t2, span);
                }
            }
        }
    }
}

fn argot_value_code(cx: &Cx<'_>, d: DefId) -> &'static str {
    match key_of(cx.tcx, d).as_str() {
        "argot_std::Secret::map" => "SEC001",
        "argot_std::Untrusted::parse" => "SEC004",
        "argot_std::Secret::declassify" => "SEC002",
        _ => "CAP004",
    }
}

fn check_ty<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>, span: Span) {
    let tcx = cx.tcx;
    let internal_ok = in_std_macro(cx, span);
    for t in subtypes(t) {
        match t.kind() {
            ty::RawPtr(..) => cx.diag(
                span,
                "SUB003",
                "raw pointers are removed".to_string(),
                "use a reference, an owned value, or an index into a Vec".to_string(),
            ),
            // `derive(Debug)` passes fields as `&dyn Debug`; users cannot write `dyn`.
            ty::Dynamic(..) if internal_ok => {}
            ty::Dynamic(..) => cx.diag(
                span,
                "SUB007",
                "trait objects are removed: the call graph is static".to_string(),
                "use an enum with a match, or a generic parameter `T: Trait`".to_string(),
            ),
            ty::Coroutine(..) | ty::CoroutineClosure(..) | ty::CoroutineWitness(..) => cx.diag(
                span,
                "SUB009",
                "`async` and coroutines are removed".to_string(),
                "write the function synchronously".to_string(),
            ),
            ty::Foreign(..) => cx.diag(span, "SUB002", "extern types are removed".to_string(), String::new()),
            ty::Adt(adt, args) => {
                let did = adt.did();
                if did.is_local() {
                    if args.types().any(|a| ty_contains(a, &is_fn_like)) {
                        cx.diag(
                            span,
                            "SUB010",
                            format!(
                                "a closure or function is stored in `{}`; closures may not be stored in fields or returned (rule 3)",
                                tcx.item_name(did)
                            ),
                            "call the closure where it is created, or pass it down as an `impl Fn` argument".to_string(),
                        );
                    }
                } else if !cx.is_argot(did) {
                    let path = real_path(tcx, did);
                    if path == "core::fmt::Arguments" && !internal_ok {
                        cx.diag(
                            span,
                            "STD001",
                            "`fmt::Arguments` may appear only inside the expansion of format!/write!/panic!: it is a type-erased bundle of fmt impls, and formatting it would run them unseen (rules 1, 3)".to_string(),
                            "take a `&str` / `String`, or a generic `T: Display`".to_string(),
                        );
                    }
                    if !allow::type_allowed(&path) && !(internal_ok && allow::macro_internal_type(&path)) {
                        let shown = tcx.def_path_str(did);
                        if let Some((code, rule, hint)) = allow::banned(&path) {
                            cx.diag(span, code, format!("`{}`: {}", shown, rule), hint.to_string());
                        } else {
                            cx.diag(
                                span,
                                "STD001",
                                format!("type `{}` is not on the std allowlist (rule 1)", shown),
                                "allowed data types: Vec, String, Option, Result, BTreeMap, BTreeSet, VecDeque, Box, tuples, arrays".to_string(),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The macro the user actually wrote (outermost expansion) must be allowlisted,
/// identified by its definition, not by the name used at the call.
fn check_expansion(cx: &Cx<'_>, span: Span) {
    if !span.from_expansion() {
        return;
    }
    let tcx = cx.tcx;
    let Some(data) = span.macro_backtrace().last() else { return };
    if let ExpnKind::Macro(_, shown) = data.kind {
        let ok = data.macro_def_id.map_or(false, |d| {
            let krate = tcx.crate_name(d.krate);
            let name = tcx.item_name(d);
            let name = name.as_str();
            match krate.as_str() {
                "core" | "std" | "alloc" => lex::ALLOWED_MACROS.contains(&name) || lex::ALLOWED_DERIVES.contains(&name),
                "argot_macros" => matches!(name, "requires" | "ensures" | "invariant" | "law" | "no_trap" | "parser"),
                _ => false,
            }
        });
        if !ok {
            cx.diag(
                data.call_site,
                "STD002",
                format!("macro `{}` is not on the allowlist (rule 1)", shown),
                format!("allowed macros: {}", lex::ALLOWED_MACROS.join(", ")),
            );
        }
    }
}

impl<'a, 'tcx> Visitor<'tcx> for Collector<'a, 'tcx> {
    fn visit_local_decl(&mut self, local: Local, decl: &LocalDecl<'tcx>) {
        if decl.ty.is_raw_ptr() && self.is_bounds_check_temp(local) {
            return;
        }
        self.check_ty(decl.ty, decl.source_info.span);
    }

    fn visit_const_operand(&mut self, c: &ConstOperand<'tcx>, _loc: Location) {
        self.check_span(c.span);
        let t = c.const_.ty();
        if let ty::FnDef(d, a) = t.kind() {
            let a = self.cx.tcx.instantiate_bound_regions_with_erased(*a);
            self.info.sites.push(Site::Use(*d, a, c.span));
            self.check_use(*d, a, c.span);
            let is_callee = self.callee.map_or(false, |p| std::ptr::eq(p, c));
            if self.cx.is_argot(*d) && !is_callee {
                // `Secret::map`, `Untrusted::parse`, `root` and the capability methods
                // are recognised at direct calls only; as values they would reach a
                // generic `Fn` or a function pointer and escape rules 3 and 4.
                self.cx.diag(
                    c.span,
                    argot_value_code(self.cx, *d),
                    format!(
                        "`{}` is used as a value; argot_std functions may only be called directly (rules 3, 4)",
                        self.cx.tcx.def_path_str(*d)
                    ),
                    "call it at the place of use, with its arguments written there".to_string(),
                );
            }
            if let DefKind::Ctor(..) = self.cx.tcx.def_kind(*d) {
                let parent = self.cx.tcx.parent(*d);
                let adt = if matches!(self.cx.tcx.def_kind(parent), DefKind::Variant) { self.cx.tcx.parent(parent) } else { parent };
                self.check_inv_construct(adt, c.span);
            }
            if Some(*d) == self.cx.main {
                self.cx.diag(
                    c.span,
                    "CAP003",
                    "`main` mints the root capabilities; it may not be called or passed around (rule 3)".to_string(),
                    "move the shared work into a function that takes the capabilities it needs".to_string(),
                );
            }
            // A `#[test]` function may call `root()`, like `main`, so it is an
            // entry point like `main`: only the test harness calls it. Called
            // or passed around by the program it would be a way to mint a
            // `Root` anywhere, a `par_map` task included.
            if self.cx.test_fns.contains(d) {
                self.cx.diag(
                    c.span,
                    "CAP003",
                    "a `#[test]` function may mint the root capabilities; it may not be called or passed around, only run by the test harness (rule 3)".to_string(),
                    "move the shared work into a function that takes the capabilities it needs, and call that from each test".to_string(),
                );
            }
            if self.cx.is_argot(*d) && key_of(self.cx.tcx, *d) == "argot_std::root" {
                // In the body of `main` itself: a closure written in `main` can be a
                // `par_map` task, and a task that mints its own `Root` holds every
                // write and nondeterministic capability.
                if Some(self.def) != self.cx.main && !self.cx.test_fns.contains(&self.def) {
                    self.cx.diag(
                        c.span,
                        "CAP001",
                        "`root()` mints all authority and may be called only in the body of `fn main`, not in a closure or another function (rule 3)".to_string(),
                        "take the capability you need as a parameter (e.g. `dir: &DirRead`)".to_string(),
                    );
                }
            }
        } else {
            if let ty::Closure(d, a) = t.kind() {
                self.info.sites.push(Site::Closure(*d, *a, c.span));
            }
            self.check_ty(t, c.span);
            if let MirConst::Unevaluated(uv, _) = c.const_ {
                let tcx = self.cx.tcx;
                check_args(self.cx, uv.args, c.span);
                if ty_contains(t, &is_fn_like) {
                    self.cx.diag(
                        c.span,
                        "SUB010",
                        "a constant may not hold a function or closure (rule 3)".to_string(),
                        "name the function at the call site".to_string(),
                    );
                }
                if uv.def.is_local() {
                    self.info.sites.push(Site::Const(uv.def, uv.args, c.span));
                } else if !matches!(tcx.crate_name(uv.def.krate).as_str(), "core" | "alloc") {
                    let key = real_path(tcx, uv.def);
                    let shown = tcx.def_path_str(uv.def);
                    match allow::banned(&key) {
                        Some((code, rule, hint)) => self.cx.diag(c.span, code, format!("`{}`: {}", shown, rule), hint.to_string()),
                        None => self.cx.diag(
                            c.span,
                            "STD001",
                            format!("constant `{}` is not on the std allowlist (rule 1)", shown),
                            "only constants of core and alloc (e.g. u64::MAX) may be used".to_string(),
                        ),
                    }
                }
            }
        }
    }

    fn visit_statement(&mut self, s: &Statement<'tcx>, loc: Location) {
        self.check_span(s.source_info.span);
        self.super_statement(s, loc);
    }

    fn visit_rvalue(&mut self, rv: &Rvalue<'tcx>, loc: Location) {
        let span = self.body.source_info(loc).span;
        let cx = self.cx;
        match rv {
            Rvalue::Cast(kind, _, to) => {
                let ok = match kind {
                    CastKind::IntToInt | CastKind::FloatToInt | CastKind::FloatToFloat | CastKind::IntToFloat => true,
                    CastKind::PointerCoercion(pc, _) => matches!(
                        pc,
                        PointerCoercion::ReifyFnPointer(_) | PointerCoercion::ClosureFnPointer(_) | PointerCoercion::Unsize
                    ),
                    CastKind::Subtype => true,
                    _ => false,
                };
                if !ok {
                    cx.diag(
                        span,
                        "SUB003",
                        format!("this cast ({:?}) involves a pointer or a transmute, which are removed", kind),
                        "only numeric `as` casts are legal".to_string(),
                    );
                }
                self.check_ty(*to, span);
                if matches!(kind, CastKind::PointerCoercion(PointerCoercion::Unsize, _))
                    && ty_contains(*to, &|t| matches!(t.kind(), ty::Dynamic(..)))
                {
                    if let Rvalue::Cast(_, op, _) = rv {
                        let from = op.ty(&self.body.local_decls, cx.tcx);
                        // `&[&dyn Debug; N]` to `&[&dyn Debug]`: nothing new is
                        // erased; each element was charged at its own coercion.
                        if !ty_contains(from, &|t| matches!(t.kind(), ty::Dynamic(..))) {
                            self.info.sites.push(Site::Unsize(from, span));
                        }
                    }
                }
            }
            // `a[i]` on a slice behind a reference is lowered to
            // `PtrMetadata(&raw const (fake) *a)` for the bounds check.  That
            // pointer cannot be written by a user and is never dereferenced.
            Rvalue::RawPtr(rustc_middle::mir::RawPtrKind::FakeForPtrMetadata, _) => {}
            Rvalue::RawPtr(..) => cx.diag(span, "SUB003", "raw pointers are removed".to_string(), "use a reference".to_string()),
            Rvalue::BinaryOp(_, ops) => {
                let lt = ops.0.ty(&self.body.local_decls, cx.tcx);
                if matches!(lt.kind(), ty::FnPtr(..) | ty::RawPtr(..)) {
                    cx.diag(
                        span,
                        "STD001",
                        "comparing function pointers would expose addresses (rule 1)".to_string(),
                        "function pointers may only be called or passed on".to_string(),
                    );
                }
            }
            Rvalue::ThreadLocalRef(..) => cx.diag(
                span,
                "SUB005",
                "thread-local state is removed".to_string(),
                "pass state as a parameter".to_string(),
            ),
            Rvalue::Aggregate(kind, _) => match &**kind {
                AggregateKind::Adt(did, ..) => self.check_inv_construct(*did, span),
                AggregateKind::Closure(d, a) => self.info.sites.push(Site::Closure(*d, *a, span)),
                AggregateKind::Coroutine(..) | AggregateKind::CoroutineClosure(..) => {
                    cx.diag(span, "SUB009", "`async` and coroutines are removed".to_string(), String::new())
                }
                AggregateKind::RawPtr(..) => cx.diag(span, "SUB003", "raw pointers are removed".to_string(), String::new()),
                _ => {}
            },
            _ => {}
        }
        self.super_rvalue(rv, loc);
    }

    fn visit_place(&mut self, place: &Place<'tcx>, ctx: PlaceContext, loc: Location) {
        let mutating = match ctx {
            PlaceContext::MutatingUse(MutatingUseContext::Drop) => false,
            PlaceContext::MutatingUse(_) => true,
            _ => false,
        };
        if mutating && !self.cx.invariants.is_empty() {
            for (base, elem) in place.iter_projections() {
                if let ProjectionElem::Field(..) = elem {
                    let bty = base.ty(&self.body.local_decls, self.cx.tcx).ty;
                    if let ty::Adt(a, _) = bty.kind() {
                        let adt = a.did();
                        if self.cx.invariants.contains(&adt) && !self.cx.in_impl_of(self.def, adt) {
                            let name = self.cx.tcx.item_name(adt);
                            self.cx.diag(
                                self.body.source_info(loc).span,
                                "INV001",
                                format!("field of `{}` written outside `impl {}`; `{}` has an #[invariant] (rule 6)", name, name, name),
                                format!("add a method to `impl {}` that performs the update and keeps the invariant", name),
                            );
                        }
                    }
                }
            }
        }
        self.super_place(place, ctx, loc);
    }

    fn visit_terminator(&mut self, t: &Terminator<'tcx>, loc: Location) {
        let span = t.source_info.span;
        self.check_span(span);
        let cx = self.cx;
        let tcx = cx.tcx;
        match &t.kind {
            TerminatorKind::Assert { msg, .. } => {
                let kind = match &**msg {
                    AssertKind::BoundsCheck { .. } => "index",
                    AssertKind::Overflow(..) | AssertKind::OverflowNeg(..) => "overflow",
                    AssertKind::DivisionByZero(..) | AssertKind::RemainderByZero(..) => "div",
                    _ => "assert",
                };
                self.info.sites.push(Site::Assert(kind, span));
            }
            TerminatorKind::Call { func, args, fn_span, .. } => {
                if let Operand::Constant(c) = func {
                    self.callee = Some(&**c as *const ConstOperand<'tcx>);
                }
                let fty = func.ty(&self.body.local_decls, tcx);
                match fty.kind() {
                    ty::FnDef(d, ga) => {
                        let ga = tcx.instantiate_bound_regions_with_erased(*ga);
                        if cx.is_argot(*d) {
                            let key = key_of(tcx, *d);
                            match key.as_str() {
                                "argot_std::Secret::map" | "argot_std::Untrusted::parse" => {
                                    let target = match args.get(1) {
                                        Some(a) => self.trace(&a.node, 0),
                                        None => Trace::Unknown,
                                    };
                                    self.info.specials.push(Special::Eliminator {
                                        parse: key.ends_with("parse"),
                                        target,
                                        span: *fn_span,
                                    });
                                }
                                "argot_std::Secret::declassify" => {
                                    self.info.specials.push(Special::Declassify { policy: ga.type_at(1), span: *fn_span })
                                }
                                "argot_std::Root::declass" => {
                                    self.info.specials.push(Special::MintDeclass { policy: ga.type_at(0), span: *fn_span })
                                }
                                _ => {}
                            }
                        }
                    }
                    ty::FnPtr(..) => {
                        let tys = args.iter().map(|a| a.node.ty(&self.body.local_decls, tcx)).collect();
                        self.info.sites.push(Site::Indirect(tys, *fn_span));
                    }
                    _ => cx.diag(
                        span,
                        "EFF900",
                        "the checker cannot resolve the target of this call; rejected (fail closed)".to_string(),
                        "call a named function or a closure parameter".to_string(),
                    ),
                }
            }
            TerminatorKind::InlineAsm { .. } => cx.diag(span, "SUB001", "inline assembly is removed".to_string(), String::new()),
            TerminatorKind::TailCall { .. } | TerminatorKind::Yield { .. } | TerminatorKind::CoroutineDrop => cx.diag(
                span,
                "SUB009",
                "coroutines and explicit tail calls are removed".to_string(),
                String::new(),
            ),
            _ => {}
        }
        self.super_terminator(t, loc);
    }
}

// ------------------------------------------------------------------- driver

/// An import may not bring a macro into scope under another name, and may
/// only import allowlisted macros: the lexical pass identifies macros by name.
fn check_use_tree<'tcx>(cx: &Cx<'tcx>, ut: &rustc_hir::UseTree<'tcx>, span: Span) {
    let tcx = cx.tcx;
    match ut.kind {
        rustc_hir::UseKind::Single(ident) => {
            // The entry point is the crate-root `fn main`, written as such.
            // rustc also takes an import named `main` (`use start as main;`,
            // `use m::main;`) as the entry point, which no `main` rule here
            // would be applied to.
            if ident.name.as_str() == "main" {
                cx.diag(
                    span,
                    "CAP003",
                    "this import brings an item into scope as `main`: the entry point must be the crate-root `fn main` itself, nothing may be imported under that name (rule 3)".to_string(),
                    "write `fn main()` at the top level of the file and call the function from it".to_string(),
                );
            }
            if let Some(rustc_hir::def::Res::Def(DefKind::Macro(..), m)) = ut.prefix.res.macro_ns {
                let name = tcx.item_name(m);
                let name = name.as_str();
                let ok = match tcx.crate_name(m.krate).as_str() {
                    "core" | "std" | "alloc" => lex::ALLOWED_MACROS.contains(&name) || lex::ALLOWED_DERIVES.contains(&name),
                    "argot_macros" => true,
                    _ => false,
                };
                if !ok || ident.name.as_str() != name {
                    cx.diag(
                        span,
                        "STD002",
                        format!("this import brings macro `{}` into scope as `{}` (rule 1)", name, ident.name),
                        format!("allowed macros, under their own names: {}", lex::ALLOWED_MACROS.join(", ")),
                    );
                }
            }
        }
        rustc_hir::UseKind::Glob => {}
        rustc_hir::UseKind::Nested { items } => {
            for (t, _, _) in items {
                check_use_tree(cx, t, span);
            }
        }
    }
}

fn structural_checks<'tcx>(cx: &Cx<'tcx>, src: &str) {
    let tcx = cx.tcx;
    let starts = lex::token_starts(src);
    for id in tcx.hir_crate_items(()).free_items() {
        let item = tcx.hir_item(id);
        if let rustc_hir::ItemKind::Use(ut) = item.kind {
            check_use_tree(cx, &ut, item.span);
        }
    }
    let drop_trait = tcx.lang_items().drop_trait();
    let fn_traits = [tcx.lang_items().fn_trait(), tcx.lang_items().fn_mut_trait(), tcx.lang_items().fn_once_trait()];
    let items = tcx.hir_crate_items(());
    let mut defs: Vec<LocalDefId> = items.definitions().collect();
    defs.extend(items.opaques());
    for ldef in defs {
        let def = ldef.to_def_id();
        let span = tcx.def_span(def);
        let kind = tcx.def_kind(def);
        if harness_generated(tcx, tcx.typeck_root_def_id(def)) {
            continue;
        }
        // Whatever a definition is, it must not come out of a macro that is not allowlisted.
        check_expansion(cx, span);
        // The lexical pass must have seen this definition as code. If rustc
        // starts a definition where the lexer saw no token (inside what it took
        // for a string or a comment), the two read different programs.
        if let Some(off) = disk_offset(tcx, span) {
            if !starts.contains(&off) {
                cx.diag(
                    span,
                    "LEX001",
                    "rustc sees a definition here where the lexical pass saw no token: the lexical checks did not read the program rustc builds (fail closed)".to_string(),
                    String::new(),
                );
            }
        }
        // `unsafe` is a keyword and the lexical pass rejects it; these are the
        // same facts read from the typed program.
        let is_unsafe = match kind {
            DefKind::Fn | DefKind::AssocFn => tcx.fn_sig(def).skip_binder().safety().is_unsafe(),
            DefKind::Impl { of_trait: true } => tcx.impl_trait_header(def).safety.is_unsafe(),
            DefKind::Trait => tcx.trait_def(def).safety.is_unsafe(),
            _ => false,
        };
        // (An allowlisted derive may expand to one: `derive(Clone)` on a `Copy`
        // type writes `unsafe impl TrivialClone`. Expansions are vetted above.)
        if is_unsafe && !span.from_expansion() {
            cx.diag(
                span,
                "SUB001",
                "`unsafe` is removed; the trusted base is rustc, the checker and argot_std only".to_string(),
                "use the safe std operation; indexing and arithmetic trap deterministically".to_string(),
            );
        }
        match kind {
            DefKind::TyAlias => check_ty(cx, tcx.type_of(def).instantiate_identity().skip_norm_wip(), span),
            DefKind::AssocTy if matches!(tcx.def_kind(tcx.parent(def)), DefKind::Impl { .. }) => {
                // Generic code reaches this type as `T::Assoc`, never by name.
                let t = tcx.type_of(def).instantiate_identity().skip_norm_wip();
                check_ty(cx, t, span);
                if ty_contains(t, &|t| matches!(t.kind(), ty::FnPtr(..) | ty::RawPtr(..)) || is_fn_like(t)) {
                    cx.diag(
                        span,
                        "SUB010",
                        "an associated type may not be a function or closure type (rule 3)".to_string(),
                        "use a data type".to_string(),
                    );
                }
            }
            DefKind::Static { .. } => cx.diag(
                span,
                "SUB004",
                "statics are removed: there is no global state".to_string(),
                "use `const`, or pass state as a parameter".to_string(),
            ),
            DefKind::ForeignMod | DefKind::ForeignTy => {
                cx.diag(span, "SUB002", "`extern` is removed: no FFI".to_string(), "take a capability as a parameter".to_string())
            }
            DefKind::Macro(..) => cx.diag(
                span,
                "SUB008",
                "user macros are removed: no invisible effect points".to_string(),
                "write a function instead".to_string(),
            ),
            DefKind::Union => cx.diag(span, "SUB015", "`union` is removed".to_string(), "use an enum".to_string()),
            DefKind::GlobalAsm => cx.diag(span, "SUB001", "global assembly is removed".to_string(), String::new()),
            DefKind::TraitAlias => cx.diag(span, "SUB014", "trait aliases are not in the subset".to_string(), String::new()),
            DefKind::OpaqueTy => cx.diag(
                span,
                "SUB010",
                "`impl Trait` in return position is removed: closures and hidden types may not be returned (rule 3)".to_string(),
                "return a concrete type (e.g. collect into a Vec), or take the closure as an `impl Fn` parameter instead".to_string(),
            ),
            DefKind::Struct | DefKind::Enum => {
                check_expansion(cx, span);
                let adt = tcx.adt_def(def);
                for f in adt.all_fields() {
                    let fty = tcx.type_of(f.did).instantiate_identity().skip_norm_wip();
                    let fspan = tcx.def_span(f.did);
                    if ty_contains(fty, &|t| matches!(t.kind(), ty::Ref(..))) {
                        cx.diag(
                            fspan,
                            "SUB012",
                            "references in struct fields are removed (they need lifetime annotations)".to_string(),
                            "store an owned value (String, Vec<T>, a clone) or an index".to_string(),
                        );
                    }
                    if ty_contains(fty, &is_fn_like) {
                        cx.diag(
                            fspan,
                            "SUB010",
                            "closures and function pointers may not be stored in fields (rule 3)".to_string(),
                            "store data; pass behaviour as an `impl Fn` argument where it is used".to_string(),
                        );
                    }
                    check_ty(cx, fty, fspan);
                }
                for (clause, pspan) in tcx.clauses_of(def).clauses {
                    if let Some(tp) = clause.as_trait_clause() {
                        if fn_traits.contains(&Some(tp.def_id())) {
                            cx.diag(
                                *pspan,
                                "SUB010",
                                "a type with an `Fn` bound stores a closure; closures may not be stored in fields (rule 3)".to_string(),
                                "pass the closure as an argument where it is used".to_string(),
                            );
                        }
                    }
                }
            }
            DefKind::Fn | DefKind::AssocFn => {
                check_expansion(cx, span);
                let sig = tcx.fn_sig(def).instantiate_identity().skip_norm_wip().skip_binder();
                let out = sig.output();
                if ty_contains(out, &|t| is_fn_like(t) || matches!(t.kind(), ty::Dynamic(..))) {
                    cx.diag(
                        span,
                        "SUB010",
                        "closures and function pointers may not be returned (rule 3)".to_string(),
                        "return data; take the closure as an `impl Fn` parameter instead".to_string(),
                    );
                }
                for t in sig.inputs_and_output.iter() {
                    check_ty(cx, t, span);
                }
                // INV002: handing out `&mut` to the inside of an invariant type.
                if let Some(imp) = tcx.impl_of_assoc(def) {
                    if let ty::Adt(a, _) = tcx.type_of(imp).instantiate_identity().skip_norm_wip().kind() {
                        if cx.invariants.contains(&a.did())
                            && ty_contains(out, &|t| matches!(t.kind(), ty::Ref(_, _, m) if m.is_mut()))
                        {
                            cx.diag(
                                span,
                                "INV002",
                                format!(
                                    "a method of `{}` returns `&mut`; that would let callers break its #[invariant] (rule 6)",
                                    tcx.item_name(a.did())
                                ),
                                "return a value or `&T`, and add a method that performs the update".to_string(),
                            );
                        }
                    }
                }
            }
            DefKind::Const | DefKind::AssocConst => {
                check_expansion(cx, span);
                let t = tcx.type_of(def).instantiate_identity().skip_norm_wip();
                if ty_contains(t, &is_fn_like) {
                    cx.diag(
                        span,
                        "SUB010",
                        "function pointers may not be stored in constants (rule 3)".to_string(),
                        "name the function at the call site".to_string(),
                    );
                }
                check_ty(cx, t, span);
            }
            DefKind::Impl { of_trait: true } => {
                let tr = tcx.impl_trait_ref(def).skip_binder().def_id;
                if Some(tr) == drop_trait {
                    cx.diag(
                        span,
                        "SUB006",
                        "user `impl Drop` is removed: no code runs at invisible points (rule 3)".to_string(),
                        "add an explicit `fn close(self, ..)` that takes the capabilities it needs".to_string(),
                    );
                }
            }
            _ => {}
        }
    }
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns true if the typed pass ran to completion.
pub fn run<'tcx>(tcx: TyCtxt<'tcx>, src: &str, facts: &mut Vec<String>) -> bool {
    // The program is the one file the lexical pass read. Any other source file
    // rustc loaded for this crate (`mod name;`, `#[path]`, `include!`) is code
    // or data the checker never lexed. (Byte offsets are only ever taken in
    // the crate root file: `byte_range`, `disk_offset`.)
    for name in foreign_source_files(tcx) {
        facts.push(format!(
            "DIAG\tSUB016\t1\t1\t{}\t{}",
            esc(&format!(
                "the build reads another source file (`{}`): out-of-line modules and included files are removed, a crate is the one file that was checked",
                name
            )),
            esc("inline the module: mod name { ... }")
        ));
    }
    let names = emit_defs(tcx, src, facts);
    let uname = |d: DefId| names.get(&d).cloned().or_else(|| def_name(tcx, d));

    let owners: Vec<LocalDefId> = tcx.hir_body_owners().collect();
    for &o in &owners {
        let _ = tcx.typeck(o);
    }
    if tcx.dcx().has_errors().is_some() {
        return false;
    }

    // Markers left by the contract attributes.
    let mut marks: HashMap<DefId, Marks> = HashMap::new();
    let mut invariants: HashSet<DefId> = HashSet::new();
    let all_defs: Vec<LocalDefId> = tcx.hir_crate_items(()).definitions().collect();
    for &ldef in &all_defs {
        let def = ldef.to_def_id();
        if !matches!(tcx.def_kind(def), DefKind::Const) {
            continue;
        }
        let name = tcx.item_name(def).to_string();
        let Some(rest) = name.strip_prefix("__ARGOT_") else { continue };
        let parent = tcx.parent(def);
        if let Some(sname) = rest.strip_prefix("INVARIANT_") {
            for &other in &all_defs {
                let o = other.to_def_id();
                if matches!(tcx.def_kind(o), DefKind::Struct) && tcx.parent(o) == parent && tcx.item_name(o).as_str() == sname {
                    invariants.insert(o);
                }
            }
        } else if matches!(tcx.def_kind(parent), DefKind::Fn | DefKind::AssocFn) {
            let m = marks.entry(parent).or_default();
            if rest.starts_with("NOTRAP_") {
                m.no_trap = true;
            } else if rest.starts_with("PARSER_") {
                m.parser = true;
            } else if rest.starts_with("LAW_") {
                m.law = true;
            }
        }
    }

    let mut foreign_impls: HashMap<DefId, Vec<ForeignImpl>> = HashMap::new();
    let mut manual: HashMap<DefId, [bool; 2]> = HashMap::new();
    let mut trait_impls: Vec<(DefId, LocalDefId)> = Vec::new();
    let mut exact_size_impls: Vec<DefId> = Vec::new();
    let mut write_impls: Vec<DefId> = Vec::new();
    for (tr, impls) in tcx.all_local_trait_impls(()) {
        for imp in impls {
            trait_impls.push((*tr, *imp));
        }
    }
    trait_impls.sort_by_key(|(_, imp)| pos(tcx, tcx.def_span(imp.to_def_id())));
    for (tr, imp) in trait_impls {
        if tr.is_local() {
            continue;
        }
        let imp = imp.to_def_id();
        let tr_path = real_path(tcx, tr);
        let fam = if tr_path == "core::cmp::Ord" || tr_path == "core::cmp::PartialOrd" {
            Some(0)
        } else if tr_path.starts_with("core::fmt::") {
            Some(1)
        } else {
            None
        };
        let hand_written = !tcx.def_span(imp).from_expansion();
        if tr_path == "core::iter::traits::exact_size::ExactSizeIterator" {
            exact_size_impls.push(imp);
        }
        if tr_path == "core::fmt::Write" {
            write_impls.push(imp);
        }
        let mut fi = ForeignImpl { imp, methods: Vec::new(), assoc_tys: Vec::new() };
        for item in tcx.associated_item_def_ids(imp) {
            match tcx.def_kind(*item) {
                DefKind::AssocFn => fi.methods.push(*item),
                DefKind::AssocTy => fi.assoc_tys.push(*item),
                _ => {}
            }
        }
        let tref = tcx.impl_trait_ref(imp).instantiate_identity().skip_norm_wip();
        let mut adts: Vec<DefId> = Vec::new();
        for arg in tref.args.iter() {
            for sub in arg.walk() {
                if let Some(t) = sub.as_type() {
                    if let ty::Adt(a, _) = t.kind() {
                        if a.did().is_local() && !adts.contains(&a.did()) {
                            adts.push(a.did());
                        }
                    }
                }
            }
        }
        for a in adts {
            if let (Some(f), true) = (fam, hand_written) {
                manual.entry(a).or_insert([false; 2])[f] = true;
            }
            foreign_impls.entry(a).or_default().push(fi.clone());
        }
    }

    // The entry point. With `--test` rustc's entry is the generated harness; the
    // program's own `main` is the crate-root function of that name.
    let test_mode = tcx.sess.opts.test;
    let mut test_fns: HashSet<DefId> = HashSet::new();
    let main = if test_mode {
        for &ldef in &all_defs {
            let def = ldef.to_def_id();
            if matches!(tcx.def_kind(def), DefKind::Const | DefKind::Static { .. }) && harness_generated(tcx, def) {
                let parent = tcx.parent(def);
                for &other in &all_defs {
                    let o = other.to_def_id();
                    if matches!(tcx.def_kind(o), DefKind::Fn)
                        && tcx.parent(o) == parent
                        && tcx.item_name(o) == tcx.item_name(def)
                        && !tcx.def_span(o).from_expansion()
                    {
                        test_fns.insert(o);
                    }
                }
            }
        }
        all_defs.iter().map(|d| d.to_def_id()).find(|d| {
            matches!(tcx.def_kind(*d), DefKind::Fn)
                && tcx.parent(*d).is_crate_root()
                && tcx.item_name(*d).as_str() == "main"
                && !tcx.def_span(*d).from_expansion()
        })
    } else {
        tcx.entry_fn(()).map(|(d, _)| d)
    };

    let mut cx = Cx {
        tcx,
        infos: HashMap::new(),
        diags: RefCell::new(BTreeSet::new()),
        marks,
        invariants,
        main,
        foreign_impls,
        manual,
        summaries: RefCell::new(HashMap::new()),
        in_progress: RefCell::new(HashSet::new()),
        names: names.clone(),
        test_fns,
    };

    structural_checks(&cx, src);

    // `main` returns `()` or `argot_std::Status`. Any other return type goes
    // through one of std's `Termination` impls, which run the `Debug` impl of
    // the error after `main` has returned and print it to the ambient stderr.
    // `Status` is exactly that type, not a type that contains it
    // (`Result<Status, E>` is std's impl again): its `Termination` impl is
    // `argot_std` code that only hands over the status.
    // The entry point is the crate-root `fn main`, written as such, and
    // nothing else has that name. rustc resolves the entry point by name in the
    // crate root, through imports and glob imports (`use m::*;` with a
    // `pub fn main` in `m`), so a second value named `main` anywhere could
    // become the entry point without being `cx.main`. (Imports under the name
    // `main` are rejected in `check_use_tree`.)
    for &ldef in &all_defs {
        let def = ldef.to_def_id();
        if Some(def) == cx.main || harness_generated(tcx, def) {
            continue;
        }
        let named_value = matches!(
            tcx.def_kind(def),
            DefKind::Fn | DefKind::Const { .. } | DefKind::Static { .. } | DefKind::Struct | DefKind::Variant | DefKind::Ctor(..)
        );
        if named_value && tcx.opt_item_name(def).map_or(false, |n| n.as_str() == "main") {
            cx.diag(
                tcx.def_span(def),
                "CAP003",
                "only the crate-root `fn main` may be named `main`: rustc finds the entry point by that name, also through imports (rule 3)".to_string(),
                "rename this item; the entry point is the `fn main` at the top level of the file".to_string(),
            );
        }
    }
    // Fail closed on the entry point rustc itself chose: it must be that function.
    if let Some(m) = cx.main {
        let plain = m.is_local()
            && matches!(tcx.def_kind(m), DefKind::Fn)
            && tcx.parent(m).is_crate_root()
            && tcx.item_name(m).as_str() == "main"
            && !tcx.def_span(m).from_expansion();
        if !plain {
            cx.diag(
                tcx.def_span(m),
                "CAP003",
                "the entry point of the program is not a `fn main` written at the top level of the file (rule 3)".to_string(),
                "write `fn main()` at the top level of the file".to_string(),
            );
        }
    }
    // A `#[test]` function is an entry point too: libtest calls
    // `Termination::report` on what it returns. A `Result` would have its
    // error printed (its `Debug` impl run) after the function has returned, and
    // a `Status` would decide whether the test passes. Tests return `()`.
    let mut tests: Vec<DefId> = cx.test_fns.iter().copied().collect();
    tests.sort_by_key(|d| tcx.def_span(*d).lo());
    for t in tests {
        let sig = tcx.fn_sig(t).instantiate_identity().skip_norm_wip().skip_binder();
        if !cx.norm(cx.env_of(t), sig.output()).is_unit() {
            cx.diag(
                tcx.def_span(t),
                "AMB001",
                "a `#[test]` function must return `()`: for any other type the test harness calls `Termination::report` on the value after the function has returned, which prints an error to ambient stderr through its Debug impl, or lets a `Status` decide the outcome of the test (rule 3)".to_string(),
                "assert on the result inside the test (`assert!(r.is_ok())`) and return nothing".to_string(),
            );
        }
    }
    if let Some(m) = cx.main {
        let sig = tcx.fn_sig(m).instantiate_identity().skip_norm_wip().skip_binder();
        let is_status = match cx.norm(cx.env_of(m), sig.output()).kind() {
            ty::Adt(adt, _) => cx.is_argot(adt.did()) && key_of(tcx, adt.did()) == "argot_std::Status",
            _ => false,
        };
        if !sig.output().is_unit() && !is_status {
            cx.diag(
                tcx.def_span(m),
                "AMB001",
                "`fn main` must return `()` or `Status`: for any other type std prints the error to ambient stderr and runs its Debug impl after `main` has returned, outside every effect set (rule 3)".to_string(),
                "match on the result in `main`, report it through `root.console`, and return `root.exit.code(n)` from `fn main() -> Status` for a non-zero exit status".to_string(),
            );
        }
    }
    // std's adaptors trust `ExactSizeIterator`: the default `len` asserts that
    // `size_hint` is exact, inside std, where no trap label can see it.
    for imp in &exact_size_impls {
        cx.diag(
            tcx.def_span(*imp),
            "STD001",
            "`ExactSizeIterator` may not be implemented by a program: std asserts that `size_hint` is exact (in `len`, `rposition`, `enumerate().next_back()`, ...) and panics if it is not (rules 1, 2)".to_string(),
            "implement `Iterator` only; collect into a Vec where a length is needed".to_string(),
        );
    }

    // Per-body pass over the MIR rustc built from the typed program.
    let mut infos: HashMap<DefId, BodyInfo<'tcx>> = HashMap::new();
    // Functions and closures first: asking for a constant's compile-time MIR may
    // consume the built MIR of bodies nested in it.
    let (fn_like, const_like): (Vec<LocalDefId>, Vec<LocalDefId>) = owners
        .iter()
        .copied()
        .partition(|o| matches!(tcx.def_kind(o.to_def_id()), DefKind::Fn | DefKind::AssocFn | DefKind::Closure));
    for &o in fn_like.iter().chain(const_like.iter()) {
        let def = o.to_def_id();
        let kind = tcx.def_kind(def);
        if harness_generated(tcx, tcx.typeck_root_def_id(def)) {
            continue;
        }
        if !matches!(
            kind,
            DefKind::Fn
                | DefKind::AssocFn
                | DefKind::Closure
                | DefKind::Const { .. }
                | DefKind::AssocConst { .. }
                | DefKind::AnonConst
                | DefKind::Static { .. }
        ) {
            // Every body is checked. A kind of body this pass does not know is
            // rejected rather than skipped.
            cx.diag(
                tcx.def_span(def),
                "EFF900",
                format!("the checker does not analyse this kind of body ({:?}); rejected (fail closed)", kind),
                "use a function or a constant".to_string(),
            );
            continue;
        }
        let const_like = !matches!(kind, DefKind::Fn | DefKind::AssocFn | DefKind::Closure);
        let built = tcx.mir_built(o);
        let body: Body<'tcx> = if !built.is_stolen() {
            built.borrow().clone()
        } else if const_like {
            // Type checking already evaluated this constant (an array length, say)
            // and consumed its freshly built MIR. The MIR kept for compile-time
            // evaluation still names every item and type the body uses.
            tcx.mir_for_ctfe(o).clone()
        } else {
            cx.diag(
                tcx.def_span(def),
                "EFF900",
                "the checker could not read this body; rejected (fail closed)".to_string(),
                "move this code out of the constant expression it is nested in".to_string(),
            );
            continue;
        };
        let mut assigns: HashMap<Local, (usize, Option<&Rvalue<'tcx>>)> = HashMap::new();
        let mut borrowed: HashSet<Local> = HashSet::new();
        for bb in body.basic_blocks.iter() {
            for s in &bb.statements {
                if let StatementKind::Assign(b) = &s.kind {
                    let (place, rv) = &**b;
                    let e = assigns.entry(place.local).or_insert((0, None));
                    e.0 += 1;
                    e.1 = if place.projection.is_empty() { Some(rv) } else { None };
                    if let Rvalue::Ref(_, _, p) | Rvalue::RawPtr(_, p) = rv {
                        borrowed.insert(p.local);
                    }
                }
            }
            if let TerminatorKind::Call { destination, .. } = &bb.terminator.kind {
                let e = assigns.entry(destination.local).or_insert((0, None));
                e.0 += 1;
                e.1 = None;
            }
        }
        let mut col = Collector { cx: &cx, body: &body, def, info: BodyInfo::default(), assigns, borrowed, callee: None };
        col.visit_body(&body);
        infos.insert(def, col.info);
    }
    cx.infos = infos;

    // Rule 2 obligations.
    let mut marked: Vec<(DefId, Marks)> = cx.marks.iter().map(|(d, m)| (*d, m.clone())).collect();
    marked.sort_by_key(|(d, _)| pos(tcx, tcx.def_span(*d)));
    for (def, m) in &marked {
        if m.parser {
            cx.check_no_trap(*def, "parser");
        } else if m.no_trap {
            cx.check_no_trap(*def, "no_trap");
        }
    }

    // Rule 4.
    cx.check_specials(facts);

    // A `&mut Formatter` hides its sink: `f.write_str(..)` is labelled pure, so
    // every sink a program can put behind a Formatter must be pure. The only
    // sinks are String and the program's own `impl fmt::Write` types.
    for imp in &write_impls {
        for item in tcx.associated_item_def_ids(*imp) {
            if !matches!(tcx.def_kind(*item), DefKind::AssocFn) {
                continue;
            }
            let s = cx.summary(*item);
            let mut why: Vec<String> = Vec::new();
            if !s.effects.is_empty() {
                why.push(format!("has effects: {}", s.effects.iter().cloned().collect::<Vec<_>>().join(",")));
            }
            if !s.traps.is_empty() {
                why.push(format!("may trap: {}", s.traps.iter().cloned().collect::<Vec<_>>().join(",")));
            }
            if s.recursive {
                why.push("is recursive".to_string());
            }
            if !s.latent.is_empty() || s.opaque {
                why.push("depends on code the checker cannot resolve".to_string());
            }
            if !why.is_empty() {
                cx.diag(
                    tcx.def_span(*item),
                    "EFF001",
                    format!(
                        "a method of a user `impl fmt::Write` must be effect-free and trap-free: a `Formatter` hides the sink it writes to, so fmt impls and helpers that write to it would perform this unseen; `{}` {} (rule 3)",
                        tcx.def_path_str(*item),
                        why.join("; ")
                    ),
                    "collect the text in a String (`write!(s, ..)` / format!) and pass the String to the capability".to_string(),
                );
            }
        }
    }

    // Facts for views and queries.
    let mut fns: Vec<DefId> = cx
        .infos
        .keys()
        .copied()
        .filter(|d| matches!(tcx.def_kind(*d), DefKind::Fn | DefKind::AssocFn) && !tcx.def_span(*d).from_expansion())
        .collect();
    fns.sort_by_key(|d| pos(tcx, tcx.def_span(*d)));
    for def in fns {
        let Some(name) = uname(def) else { continue };
        let s = cx.summary(def);
        let fenv = cx.env_of(def);
        if s.opaque && cx.diags.borrow().is_empty() {
            cx.diag(
                tcx.def_span(def),
                "EFF900",
                "the checker could not compute the effects of this function; rejected (fail closed)".to_string(),
                "simplify the generic or higher-order code it calls".to_string(),
            );
        }
        let sig = tcx.fn_sig(def).instantiate_identity().skip_norm_wip().skip_binder();
        let idents = tcx.fn_arg_idents(def);
        let mut params: Vec<(String, BTreeSet<String>)> = Vec::new();
        for (i, t) in sig.inputs().iter().enumerate() {
            let pname = idents.get(i).and_then(|x| x.as_ref()).map(|x| x.name.to_string()).unwrap_or_else(|| format!("arg{}", i));
            let mut caps = BTreeSet::new();
            cx.caps_in_ty(fenv, *t, &mut caps, &mut Vec::new(), &mut HashSet::new());
            params.push((pname, caps));
        }
        let effects: Vec<String> = s
            .effects
            .iter()
            .map(|e| {
                let base = e.split('(').next().unwrap_or(e);
                let holders: Vec<&str> = params
                    .iter()
                    .filter(|(_, caps)| caps.iter().any(|c| allow::effects_of_cap(c).contains(&base)))
                    .map(|(n, _)| n.as_str())
                    .collect();
                if e.contains('(') || holders.is_empty() { e.clone() } else { format!("{}({})", e, holders.join(",")) }
            })
            .collect();
        let m = cx.marks.get(&def).cloned().unwrap_or_default();
        let mut flags: Vec<&str> = Vec::new();
        if m.no_trap {
            flags.push("no_trap");
        }
        if m.parser {
            flags.push("parser");
        }
        if m.law {
            flags.push("law");
        }
        if s.recursive {
            flags.push("recursive");
        }
        let head = tcx.sess.source_map().span_to_snippet(tcx.def_span(def)).unwrap_or_default();
        let (line, _) = pos(tcx, tcx.def_span(def));
        facts.push(format!(
            "FN\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            name,
            esc(&collapse_ws(&head)),
            effects.join(","),
            s.traps.iter().cloned().collect::<Vec<_>>().join(","),
            s.latent.iter().cloned().collect::<Vec<_>>().join(","),
            flags.join(","),
            line
        ));
        // Who holds a Declass<P> (the reachable declassification authority).
        for t in sig.inputs().iter() {
            for t in subtypes(*t) {
                if let ty::Adt(a, ga) = t.kind() {
                    if cx.is_argot(a.did()) && tcx.item_name(a.did()).as_str() == "Declass" {
                        facts.push(format!("HOLDER\t{}\t{}", ga.type_at(0), name));
                    }
                }
            }
        }
    }

    // Secret fields, for `query flows --from Type.field`.
    for &ldef in &all_defs {
        let def = ldef.to_def_id();
        if !matches!(tcx.def_kind(def), DefKind::Struct | DefKind::Enum) {
            continue;
        }
        let Some(tname) = uname(def) else { continue };
        for f in tcx.adt_def(def).all_fields() {
            let fty = cx.norm(cx.env_of(def), tcx.type_of(f.did).instantiate_identity().skip_norm_wip());
            for t in subtypes(fty) {
                if let ty::Adt(a, ga) = t.kind() {
                    if cx.is_argot(a.did()) && tcx.item_name(a.did()).as_str() == "Secret" {
                        facts.push(format!("SECRET\t{}.{}\t{}", tname, f.name, ga.type_at(1)));
                    }
                }
            }
        }
    }

    for d in cx.diags.borrow().iter() {
        facts.push(format!("DIAG\t{}\t{}\t{}\t{}\t{}", d.code, d.line, d.col, esc(&d.rule), esc(&d.hint)));
    }
    facts.push("TYPED\tok".to_string());
    true
}
