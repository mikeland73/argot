//! Per-file extraction with tree-sitter: definitions, hashes, raw (unresolved) references.
//! Everything here depends on one file only, so it can be cached by content hash.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tree_sitter::{Node, Parser};

use crate::util::{collapse_ws, guard_of, sha_hex};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Seg {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Recv {
    /// `self.method()`
    SelfType,
    /// `self.field.method()`
    SelfField(String),
    /// receiver is a local with a declared type path
    Typed(Vec<String>),
    /// receiver is a local initialised by `Type::function(..)`; usable when that function
    /// is declared to return `Self` or its own type
    Ctor(Vec<String>),
    /// receiver is known not to be a workspace type (primitive, tuple, slice ...)
    External,
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum RawRef {
    /// `shadowed`: a local binding (let, parameter, closure parameter, nested item) of the first
    /// segment's name is in effect somewhere at or before this position in the same function,
    /// so the reference may be to that local instead.
    Path { segs: Vec<Seg>, call: bool, stmt: u32, shadowed: bool },
    Method { name: Seg, recv: Recv, stmt: u32 },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fn,
    Method,
    Struct,
    Enum,
    Const,
    Static,
    Trait,
    Impl,
    Type,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Fn => "fn",
            Kind::Method => "method",
            Kind::Struct => "struct",
            Kind::Enum => "enum",
            Kind::Const => "const",
            Kind::Static => "static",
            Kind::Trait => "trait",
            Kind::Impl => "impl",
            Kind::Type => "type",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RawDef {
    /// Name relative to the file's module, e.g. `Inventory.reserve` or `tests.bolt`.
    pub local: String,
    /// Inline module path inside the file (e.g. `["tests"]`).
    pub module: Vec<String>,
    pub kind: Kind,
    pub ident: Option<Seg>,
    /// Full span, including attached doc comments and attributes.
    pub start: usize,
    pub end: usize,
    /// Start of the item itself (after docs and attributes).
    pub item_start: usize,
    /// One-line signature (fn: everything before the body; others: the header).
    pub sig: String,
    pub body_hash: String,
    pub iface_hash: String,
    pub is_pub: bool,
    pub is_test: bool,
    /// For impls and their members: path of the implementing type.
    pub impl_type: Option<Vec<Seg>>,
    /// For trait impls and their members: last segment of the trait path.
    pub impl_trait: Option<String>,
    /// Index of the containing impl or trait definition in this file.
    pub parent: Option<usize>,
    pub refs: Vec<RawRef>,
    pub stmts: Vec<(usize, usize)>,
    /// Struct fields with a plain type path.
    pub fields: Vec<(String, Vec<String>)>,
    pub type_params: Vec<String>,
    /// `use` declarations inside the body; each applies to the byte range of its block.
    pub block_uses: Vec<BlockUse>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BlockUse {
    pub alias: String,
    pub path: Vec<Seg>,
    pub glob: bool,
    /// Byte range of the enclosing block.
    pub start: usize,
    pub end: usize,
    pub stmt: u32,
}

impl RawDef {
    pub fn guard(&self) -> String {
        guard_of(&self.body_hash)
    }
    pub fn iguard(&self) -> String {
        guard_of(&self.iface_hash)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UseEntry {
    pub alias: String,
    pub path: Vec<Seg>,
    pub glob: bool,
    pub module: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FileIndex {
    pub hash: String,
    pub defs: Vec<RawDef>,
    pub uses: Vec<UseEntry>,
    /// Inline modules declared in this file: (path, body start, body end).
    pub inline_mods: Vec<(Vec<String>, usize, usize)>,
    pub parse_errors: usize,
    /// Number of top-level items of any kind (definitions, modules, uses, macros ...).
    pub top_items: usize,
    /// Every identifier-like token of the file, by position class. Used to refuse a rename
    /// onto a name that is already in use.
    pub names: Names,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Names {
    /// directly after a `.`: fields and method calls
    pub dot: BTreeSet<String>,
    /// after `::`
    pub scoped: BTreeSet<String>,
    /// everything else, plus `{name}` occurrences inside any string literal
    pub bare: BTreeSet<String>,
}

/// Rows (0-based) of `text` that begin inside a multi-line string literal. Their leading
/// whitespace is part of the string value and must never be re-indented.
pub fn protected_rows(text: &str) -> BTreeSet<usize> {
    let mut rows = BTreeSet::new();
    if !text.contains('"') {
        return rows;
    }
    let Some(tree) = parser().parse(text, None) else { return rows };
    let mut stack = vec![tree.root_node()];
    while let Some(n) = stack.pop() {
        if matches!(n.kind(), "string_literal" | "raw_string_literal") {
            let (a, b) = (n.start_position().row, n.end_position().row);
            rows.extend(a + 1..=b);
            continue;
        }
        stack.extend(children(n));
    }
    rows
}

/// Removes the common indentation of code without touching the inside of string literals.
pub fn dedent_code(text: &str) -> String {
    crate::util::dedent(text, &protected_rows(text))
}

/// Indents code without touching the inside of string literals.
pub fn indent_code(text: &str, prefix: &str) -> String {
    crate::util::indent(text, prefix, &protected_rows(text))
}

fn inline_format_names(lit: &str) -> Vec<(usize, &str)> {
    let bytes = lit.as_bytes();
    let mut out = Vec::new();
    let mut k = 0;
    while k < bytes.len() {
        if bytes[k] == b'{' {
            if bytes.get(k + 1) == Some(&b'{') {
                k += 2;
                continue;
            }
            let mut e = k + 1;
            while e < bytes.len() && (bytes[e].is_ascii_alphanumeric() || bytes[e] == b'_') {
                e += 1;
            }
            let name = &lit[k + 1..e];
            let closes = matches!(bytes.get(e), Some(b'}') | Some(b':'));
            if closes && !name.is_empty() && !name.as_bytes()[0].is_ascii_digit() {
                out.push((k + 1, name));
            }
            k = e;
        }
        k += 1;
    }
    out
}

fn collect_names(src: &str, root: Node, out: &mut Names) {
    let mut leaves: Vec<Node> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if is_comment(n.kind()) {
            continue;
        }
        if matches!(n.kind(), "string_literal" | "raw_string_literal") {
            for (_, name) in inline_format_names(&src[n.start_byte()..n.end_byte()]) {
                out.bare.insert(name.to_string());
            }
            continue;
        }
        if n.child_count() == 0 {
            leaves.push(n);
        } else {
            let mut kids = children(n);
            kids.reverse();
            stack.extend(kids);
        }
    }
    // the stack pops in source order because children were pushed reversed
    for (i, leaf) in leaves.iter().enumerate() {
        if !matches!(
            leaf.kind(),
            "identifier" | "type_identifier" | "field_identifier" | "shorthand_field_identifier" | "primitive_type"
        ) {
            continue;
        }
        let text = src[leaf.start_byte()..leaf.end_byte()].to_string();
        let prev = if i > 0 { &src[leaves[i - 1].start_byte()..leaves[i - 1].end_byte()] } else { "" };
        match prev {
            "." => out.dot.insert(text),
            "::" => out.scoped.insert(text),
            _ => out.bare.insert(text),
        };
    }
}

/// Index of the format-string argument of the std formatting macros.
fn format_arg_index(mac: &str) -> Option<usize> {
    match mac {
        "format" | "print" | "println" | "eprint" | "eprintln" | "panic" | "format_args" | "unreachable"
        | "todo" | "unimplemented" => Some(0),
        "write" | "writeln" | "assert" | "debug_assert" => Some(1),
        "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(2),
        _ => None,
    }
}

pub fn parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("tree-sitter-rust grammar loads");
    parser
}

pub fn dump(src: &str) -> String {
    let tree = parser().parse(src, None).expect("parse");
    tree.root_node().to_sexp()
}

pub fn parse_file(src: &str) -> FileIndex {
    let tree = parser().parse(src, None).expect("tree-sitter returns a tree");
    let mut ex = Extractor { src, out: FileIndex::default() };
    ex.out.hash = sha_hex(src.as_bytes());
    ex.out.parse_errors = count_errors(tree.root_node());
    ex.out.top_items = children(tree.root_node())
        .iter()
        .filter(|c| c.is_named() && !is_comment(c.kind()) && c.kind() != "attribute_item")
        .count();
    let mut names = Names::default();
    collect_names(src, tree.root_node(), &mut names);
    ex.out.names = names;
    ex.items(tree.root_node(), &[], false, None);
    ex.out
}

fn count_errors(node: Node) -> usize {
    if !node.has_error() {
        return 0;
    }
    let mut n = usize::from(node.is_error() || node.is_missing());
    for i in 0..node.child_count() {
        n += count_errors(node.child(i).unwrap());
    }
    n
}

struct Extractor<'a> {
    src: &'a str,
    out: FileIndex,
}

struct Container {
    index: usize,
    prefix: String,
    impl_type: Option<Vec<Seg>>,
    impl_trait: Option<String>,
    type_params: Vec<String>,
    is_trait: bool,
}

fn children(node: Node) -> Vec<Node> {
    (0..node.child_count()).filter_map(|i| node.child(i)).collect()
}

fn is_comment(kind: &str) -> bool {
    kind == "line_comment" || kind == "block_comment"
}

impl<'a> Extractor<'a> {
    fn text(&self, node: Node) -> &'a str {
        &self.src[node.start_byte()..node.end_byte()]
    }

    fn seg(&self, node: Node) -> Seg {
        Seg { text: self.text(node).to_string(), start: node.start_byte(), end: node.end_byte() }
    }

    /// Leaf token texts of a node, optionally skipping comments and some subtrees.
    fn tokens(&self, node: Node, skip_comments: bool, skip: &dyn Fn(Node) -> bool, out: &mut Vec<&'a str>) {
        if skip(node) || (skip_comments && is_comment(node.kind())) {
            return;
        }
        if node.child_count() == 0 || node.kind() == "string_literal" || is_comment(node.kind()) {
            out.push(self.text(node));
            return;
        }
        for child in children(node) {
            self.tokens(child, skip_comments, skip, out);
        }
    }

    fn hash_tokens(tokens: &[&str]) -> String {
        sha_hex(tokens.join("\u{1f}").as_bytes())
    }

    fn items(&mut self, parent: Node, module: &[String], in_test: bool, container: Option<&Container>) {
        let mut pending: Vec<Node> = Vec::new();
        for child in children(parent) {
            let kind = child.kind();
            let text = self.text(child);
            let is_doc = (kind == "line_comment" && (text.starts_with("///") && !text.starts_with("////")))
                || (kind == "block_comment" && text.starts_with("/**") && !text.starts_with("/***"));
            if kind == "attribute_item" || is_doc {
                pending.push(child);
                continue;
            }
            let lead = std::mem::take(&mut pending);
            let attr_text: String = lead
                .iter()
                .filter(|n| n.kind() == "attribute_item")
                .map(|n| collapse_ws(self.text(*n)))
                .collect::<Vec<_>>()
                .join(" ");
            let test_here = in_test || attr_text.contains("cfg(test)") || attr_text.contains("#[test]");
            match kind {
                "mod_item" => {
                    let name = child.child_by_field_name("name").map(|n| self.text(n).to_string());
                    if let (Some(name), Some(body)) = (name, child.child_by_field_name("body")) {
                        let mut path = module.to_vec();
                        path.push(name);
                        self.out.inline_mods.push((path.clone(), body.start_byte(), body.end_byte()));
                        self.items(body, &path, test_here, None);
                    }
                }
                "use_declaration" => {
                    if let Some(arg) = child.child_by_field_name("argument") {
                        let mut uses = Vec::new();
                        self.use_tree(arg, Vec::new(), module, &mut uses);
                        self.out.uses.extend(uses);
                    }
                }
                "function_item" | "function_signature_item" | "struct_item" | "enum_item" | "union_item"
                | "const_item" | "static_item" | "trait_item" | "impl_item" | "type_item" => {
                    if kind == "type_item" && container.is_some() {
                        continue;
                    }
                    self.def(child, &lead, module, test_here, container);
                }
                _ => {}
            }
        }
    }

    fn use_tree(&self, node: Node, prefix: Vec<Seg>, module: &[String], out: &mut Vec<UseEntry>) {
        match node.kind() {
            "use_as_clause" => {
                let path = node.child_by_field_name("path").and_then(|p| self.flatten(p));
                let alias = node.child_by_field_name("alias").map(|a| self.text(a).to_string());
                if let (Some(path), Some(alias)) = (path, alias) {
                    let mut full = prefix;
                    full.extend(path);
                    out.push(UseEntry { alias, path: full, glob: false, module: module.to_vec() });
                }
            }
            "scoped_use_list" => {
                let mut full = prefix;
                if let Some(path) = node.child_by_field_name("path").and_then(|p| self.flatten(p)) {
                    full.extend(path);
                }
                if let Some(list) = node.child_by_field_name("list") {
                    for item in children(list) {
                        if item.is_named() {
                            self.use_tree(item, full.clone(), module, out);
                        }
                    }
                }
            }
            "use_list" => {
                for item in children(node) {
                    if item.is_named() {
                        self.use_tree(item, prefix.clone(), module, out);
                    }
                }
            }
            "use_wildcard" => {
                let mut full = prefix;
                for item in children(node) {
                    if let Some(path) = self.flatten(item) {
                        full.extend(path);
                    }
                }
                out.push(UseEntry { alias: "*".into(), path: full, glob: true, module: module.to_vec() });
            }
            _ => {
                if let Some(path) = self.flatten(node) {
                    let mut full = prefix;
                    full.extend(path);
                    // `use a::b::{self}` imports `b`
                    if full.len() > 1 && full.last().map(|s| s.text.as_str()) == Some("self") {
                        full.pop();
                    }
                    if let Some(last) = full.last() {
                        let alias = last.text.clone();
                        out.push(UseEntry { alias, path: full, glob: false, module: module.to_vec() });
                    }
                }
            }
        }
    }

    /// Flattens a path-like node into segments. Generic arguments are dropped.
    fn flatten(&self, node: Node) -> Option<Vec<Seg>> {
        match node.kind() {
            "identifier" | "type_identifier" | "crate" | "self" | "super" | "metavariable" => {
                Some(vec![self.seg(node)])
            }
            "scoped_identifier" | "scoped_type_identifier" => {
                let mut segs = match node.child_by_field_name("path") {
                    Some(path) => self.flatten(path)?,
                    None => return None,
                };
                segs.push(self.seg(node.child_by_field_name("name")?));
                Some(segs)
            }
            "generic_type" | "generic_type_with_turbofish" => self.flatten(node.child_by_field_name("type")?),
            _ => None,
        }
    }

    /// Type node -> declared type path, with references stripped.
    fn type_path(&self, node: Node, type_params: &[String]) -> Recv {
        match node.kind() {
            "reference_type" => match node.child_by_field_name("type") {
                Some(inner) => self.type_path(inner, type_params),
                None => Recv::Unknown,
            },
            "type_identifier" | "scoped_type_identifier" | "generic_type" => match self.flatten(node) {
                Some(segs) => {
                    let names: Vec<String> = segs.into_iter().map(|s| s.text).collect();
                    if names.len() == 1 && type_params.contains(&names[0]) {
                        Recv::Unknown
                    } else {
                        Recv::Typed(names)
                    }
                }
                None => Recv::Unknown,
            },
            "primitive_type" | "tuple_type" | "array_type" | "unit_type" | "never_type" => Recv::External,
            _ => Recv::Unknown,
        }
    }

    fn type_param_names(&self, node: Node) -> Vec<String> {
        let mut names = Vec::new();
        if let Some(params) = node.child_by_field_name("type_parameters") {
            let mut stack = vec![params];
            while let Some(n) = stack.pop() {
                if n.kind() == "type_identifier" {
                    names.push(self.text(n).to_string());
                    continue;
                }
                // only the declared names, not their bounds
                if n.kind() == "trait_bounds" {
                    continue;
                }
                stack.extend(children(n));
            }
        }
        names
    }

    fn def(&mut self, node: Node, lead: &[Node], module: &[String], is_test: bool, container: Option<&Container>) {
        let kind_str = node.kind();
        let start = lead.first().map(|n| n.start_byte()).unwrap_or(node.start_byte());
        let name_node = node.child_by_field_name("name");
        let body = node.child_by_field_name("body");
        let mut type_params = container.map(|c| c.type_params.clone()).unwrap_or_default();
        type_params.extend(self.type_param_names(node));

        let mut impl_type = container.and_then(|c| c.impl_type.clone());
        let mut impl_trait = container.and_then(|c| c.impl_trait.clone());
        let kind = match kind_str {
            "function_item" | "function_signature_item" => {
                if container.is_some() { Kind::Method } else { Kind::Fn }
            }
            "struct_item" | "union_item" => Kind::Struct,
            "enum_item" => Kind::Enum,
            "const_item" => Kind::Const,
            "static_item" => Kind::Static,
            "trait_item" => Kind::Trait,
            "impl_item" => Kind::Impl,
            _ => Kind::Type,
        };

        let own_name = if kind == Kind::Impl {
            let ty = node.child_by_field_name("type").and_then(|t| self.flatten(t));
            let tr = node
                .child_by_field_name("trait")
                .and_then(|t| self.flatten(t))
                .and_then(|segs| segs.last().map(|s| s.text.clone()));
            let type_name = match &ty {
                Some(segs) => segs.last().map(|s| s.text.clone()).unwrap_or_default(),
                None => collapse_ws(node.child_by_field_name("type").map(|t| self.text(t)).unwrap_or("?"))
                    .replace(' ', ""),
            };
            impl_type = ty;
            impl_trait = tr.clone();
            match tr {
                Some(tr) => format!("{type_name}.impl.{tr}"),
                None => format!("{type_name}.impl"),
            }
        } else {
            match name_node {
                Some(n) => self.text(n).to_string(),
                None => return,
            }
        };

        let mut local_parts: Vec<String> = module.to_vec();
        if let Some(c) = container {
            local_parts.push(c.prefix.clone());
        }
        local_parts.push(own_name.clone());
        let mut local = local_parts.join(".");
        // Disambiguate duplicates (several impl blocks, cfg-gated twins) in source order.
        let dupes = self.out.defs.iter().filter(|d| d.local == local || d.local.starts_with(&format!("{local}#"))).count();
        if dupes > 0 {
            local = format!("{local}#{}", dupes + 1);
        }

        // Signature text.
        let sig_end = match kind {
            Kind::Const | Kind::Static => node
                .child_by_field_name("value")
                .map(|v| {
                    let before = &self.src[node.start_byte()..v.start_byte()];
                    node.start_byte() + before.trim_end().trim_end_matches('=').trim_end().len()
                })
                .unwrap_or(node.end_byte()),
            _ => body.map(|b| b.start_byte()).unwrap_or(node.end_byte()),
        };
        let sig = collapse_ws(self.src[node.start_byte()..sig_end].trim_end_matches(';'));

        // Hashes.
        let mut body_tokens = Vec::new();
        for n in lead {
            self.tokens(*n, false, &|_| false, &mut body_tokens);
        }
        self.tokens(node, false, &|_| false, &mut body_tokens);
        let body_hash = Self::hash_tokens(&body_tokens);

        let mut iface_tokens = Vec::new();
        for n in lead.iter().filter(|n| n.kind() == "attribute_item") {
            self.tokens(*n, true, &|_| false, &mut iface_tokens);
        }
        let node_id = node.id();
        let value_id = node.child_by_field_name("value").map(|v| v.id());
        let body_id = body.map(|b| b.id());
        let skip = |n: Node| -> bool {
            match kind {
                Kind::Fn | Kind::Method => Some(n.id()) == body_id,
                Kind::Const | Kind::Static => Some(n.id()) == value_id,
                Kind::Trait | Kind::Impl => {
                    // member bodies and constant values are not interface
                    n.id() != node_id
                        && n.parent().map_or(false, |p| {
                            (matches!(p.kind(), "function_item") && p.child_by_field_name("body").map(|b| b.id()) == Some(n.id()))
                                || (matches!(p.kind(), "const_item") && p.child_by_field_name("value").map(|b| b.id()) == Some(n.id()))
                        })
                }
                _ => false,
            }
        };
        self.tokens(node, true, &skip, &mut iface_tokens);
        let iface_hash = Self::hash_tokens(&iface_tokens);

        let is_pub = children(node).iter().any(|c| c.kind() == "visibility_modifier")
            || container.map_or(false, |c| c.is_trait || c.impl_trait.is_some());

        // Statements of a function body.
        let mut stmts = Vec::new();
        if matches!(kind, Kind::Fn | Kind::Method) {
            if let Some(b) = body {
                for c in children(b) {
                    if c.is_named() && !is_comment(c.kind()) {
                        stmts.push((c.start_byte(), c.end_byte()));
                    }
                }
            }
        }

        // Struct fields.
        let mut fields = Vec::new();
        if kind == Kind::Struct {
            if let Some(b) = body {
                for f in children(b) {
                    if f.kind() == "field_declaration" {
                        if let (Some(n), Some(t)) = (f.child_by_field_name("name"), f.child_by_field_name("type")) {
                            if let Recv::Typed(path) = self.type_path(t, &type_params) {
                                fields.push((self.text(n).to_string(), path));
                            }
                        }
                    }
                }
            }
        }

        let index = self.out.defs.len();
        self.out.defs.push(RawDef {
            local,
            module: module.to_vec(),
            kind,
            ident: if kind == Kind::Impl { None } else { name_node.map(|n| self.seg(n)) },
            start,
            end: node.end_byte(),
            item_start: node.start_byte(),
            sig,
            body_hash,
            iface_hash,
            is_pub,
            is_test,
            impl_type: impl_type.clone(),
            impl_trait: impl_trait.clone(),
            parent: container.map(|c| c.index),
            refs: Vec::new(),
            stmts: stmts.clone(),
            fields,
            type_params: type_params.clone(),
            block_uses: Vec::new(),
        });

        // References.
        let mut refs = Vec::new();
        let mut block_uses = Vec::new();
        {
            let mut walker = RefWalker {
                ex: self,
                locals: BTreeMap::new(),
                binding_nodes: BTreeSet::new(),
                block_uses: &mut block_uses,
                top: node.id(),
                env: BTreeMap::new(),
                stmts: &stmts,
                type_params: &type_params,
                members_of: if matches!(kind, Kind::Impl | Kind::Trait) { body.map(|b| b.id()) } else { None },
                out: &mut refs,
            };
            walker.collect_bindings(node);
            walker.walk(node, true);
        }
        self.out.defs[index].refs = refs;
        self.out.defs[index].block_uses = block_uses;

        // Members.
        if matches!(kind, Kind::Impl | Kind::Trait) {
            if let Some(b) = body {
                let prefix = if kind == Kind::Trait {
                    own_name.clone()
                } else {
                    let type_name = own_name.split(".impl").next().unwrap_or("").to_string();
                    match &impl_trait {
                        Some(tr) => format!("{type_name}.{tr}"),
                        None => type_name,
                    }
                };
                let c = Container {
                    index,
                    prefix,
                    impl_type,
                    impl_trait,
                    type_params,
                    is_trait: kind == Kind::Trait,
                };
                self.items(b, module, is_test, Some(&c));
            }
        }
    }
}

struct RefWalker<'a, 'b> {
    ex: &'b Extractor<'a>,
    /// local name -> first byte offset from which the binding can be in effect
    locals: BTreeMap<String, usize>,
    /// identifier nodes that are themselves bindings (pattern positions)
    binding_nodes: BTreeSet<usize>,
    block_uses: &'b mut Vec<BlockUse>,
    top: usize,
    env: BTreeMap<String, Recv>,
    stmts: &'b [(usize, usize)],
    type_params: &'b [String],
    /// Body of an impl/trait: its members are separate definitions and are not walked.
    members_of: Option<usize>,
    out: &'b mut Vec<RawRef>,
}

impl<'a, 'b> RefWalker<'a, 'b> {
    fn stmt_of(&self, offset: usize) -> u32 {
        self.stmts
            .iter()
            .position(|(s, e)| offset >= *s && offset < *e)
            .map(|i| i as u32 + 1)
            .unwrap_or(0)
    }

    fn shadowed(&self, name: &str, at: usize) -> bool {
        self.locals.get(name).map_or(false, |from| at >= *from)
    }

    fn bind(&mut self, name: &str, ty: Recv, from: usize) {
        let slot = self.locals.entry(name.to_string()).or_insert(from);
        *slot = (*slot).min(from);
        match self.env.get(name) {
            None => {
                self.env.insert(name.to_string(), ty);
            }
            Some(existing) if *existing == ty => {}
            Some(_) => {
                self.env.insert(name.to_string(), Recv::Unknown);
            }
        }
    }

    fn pattern_names(&mut self, node: Node, out: &mut Vec<String>) {
        match node.kind() {
            "identifier" | "shorthand_field_identifier" => {
                let text = self.ex.text(node);
                if text.chars().next().map_or(false, |c| c.is_lowercase() || c == '_') {
                    out.push(text.to_string());
                    self.binding_nodes.insert(node.id());
                }
            }
            "scoped_identifier" | "scoped_type_identifier" | "type_identifier" => {}
            _ => {
                for c in children(node) {
                    // in `Foo(x)` / `Foo { a: x }` the `type` field is a path, not a binding
                    self.pattern_names(c, out);
                }
            }
        }
    }

    fn collect_bindings(&mut self, node: Node) {
        if Some(node.id()) == self.members_of {
            return;
        }
        let kind = node.kind();
        if node.id() != self.top {
            // items declared inside a body shadow outer names for the whole block
            if matches!(
                kind,
                "function_item" | "struct_item" | "enum_item" | "union_item" | "const_item" | "static_item"
                    | "type_item" | "trait_item" | "mod_item"
            ) {
                if let Some(n) = node.child_by_field_name("name") {
                    let name = self.ex.text(n).to_string();
                    self.bind(&name, Recv::Unknown, 0);
                }
            }
            if kind == "use_declaration" {
                if let (Some(arg), Some(block)) = (node.child_by_field_name("argument"), node.parent()) {
                    let mut uses = Vec::new();
                    self.ex.use_tree(arg, Vec::new(), &[], &mut uses);
                    let stmt = self.stmt_of(node.start_byte());
                    for u in uses {
                        self.block_uses.push(BlockUse {
                            alias: u.alias,
                            path: u.path,
                            glob: u.glob,
                            start: block.start_byte(),
                            end: block.end_byte(),
                            stmt,
                        });
                    }
                }
                return;
            }
        }
        let pattern = match kind {
            "parameter" | "let_declaration" | "for_expression" | "let_condition" | "match_arm" => {
                node.child_by_field_name("pattern")
            }
            "closure_parameters" => Some(node),
            _ => None,
        };
        if let Some(pattern) = pattern {
            let mut names = Vec::new();
            self.pattern_names(pattern, &mut names);
            let simple = pattern.kind() == "identifier"
                || (pattern.kind() == "mut_pattern");
            let mut ty = Recv::Unknown;
            if simple && matches!(kind, "parameter" | "let_declaration") {
                if let Some(t) = node.child_by_field_name("type") {
                    ty = self.ex.type_path(t, self.type_params);
                } else if let Some(v) = node.child_by_field_name("value") {
                    if v.kind() == "struct_expression" {
                        if let Some(n) = v.child_by_field_name("name") {
                            ty = self.ex.type_path(n, self.type_params);
                        }
                    } else if v.kind() == "call_expression" {
                        if let Some(f) = v.child_by_field_name("function") {
                            if f.kind() == "scoped_identifier" {
                                if let Some(segs) = self.ex.flatten(f) {
                                    ty = Recv::Ctor(segs.into_iter().map(|s| s.text).collect());
                                }
                            }
                        }
                    }
                }
            }
            // a `let` binding is in effect only after its statement; everything else from its pattern
            let from = if kind == "let_declaration" { node.end_byte() } else { pattern.start_byte() };
            for name in names {
                self.bind(&name, ty.clone(), from);
            }
        }
        for c in children(node) {
            self.collect_bindings(c);
        }
    }

    fn recv_of(&self, node: Node) -> Recv {
        match node.kind() {
            "self" => Recv::SelfType,
            "identifier" => self.env.get(self.ex.text(node)).cloned().unwrap_or(Recv::Unknown),
            "field_expression" => {
                let value = node.child_by_field_name("value");
                let field = node.child_by_field_name("field");
                match (value, field) {
                    (Some(v), Some(f)) if v.kind() == "self" => Recv::SelfField(self.ex.text(f).to_string()),
                    _ => Recv::Unknown,
                }
            }
            "reference_expression" => node
                .child_by_field_name("value")
                .map(|v| self.recv_of(v))
                .unwrap_or(Recv::Unknown),
            "parenthesized_expression" => children(node)
                .into_iter()
                .find(|c| c.is_named())
                .map(|c| self.recv_of(c))
                .unwrap_or(Recv::Unknown),
            "string_literal" | "integer_literal" | "float_literal" | "boolean_literal" | "char_literal" => {
                Recv::External
            }
            _ => Recv::Unknown,
        }
    }

    fn path(&mut self, node: Node, call: bool) -> bool {
        let Some(segs) = self.ex.flatten(node) else { return false };
        if segs.len() == 1 {
            let text = segs[0].text.as_str();
            if matches!(text, "self" | "crate" | "super" | "Self") || self.binding_nodes.contains(&node.id()) {
                return true;
            }
        }
        let stmt = self.stmt_of(segs[0].start);
        let shadowed = self.shadowed(&segs[0].text, segs[0].start);
        self.out.push(RawRef::Path { segs, call, stmt, shadowed });
        true
    }

    fn walk(&mut self, node: Node, top: bool) {
        if Some(node.id()) == self.members_of {
            return;
        }
        let kind = node.kind();
        match kind {
            "line_comment" | "block_comment" | "string_literal" | "raw_string_literal" | "char_literal"
            | "attribute_item" | "inner_attribute_item" | "macro_definition" | "use_declaration"
            | "lifetime" | "label" | "self" | "field_identifier" | "primitive_type" => {}
            "identifier" | "type_identifier" => {
                self.path(node, false);
            }
            "scoped_identifier" | "scoped_type_identifier" => {
                if !self.path(node, false) {
                    for c in children(node) {
                        self.walk(c, false);
                    }
                }
            }
            "call_expression" => {
                let function = node.child_by_field_name("function");
                if let Some(mut f) = function {
                    let mut turbofish = None;
                    if f.kind() == "generic_function" {
                        turbofish = f.child_by_field_name("type_arguments");
                        if let Some(inner) = f.child_by_field_name("function") {
                            f = inner;
                        }
                    }
                    match f.kind() {
                        "field_expression" => {
                            let value = f.child_by_field_name("value");
                            if let Some(field) = f.child_by_field_name("field") {
                                if field.kind() == "field_identifier" {
                                    let recv = value.map(|v| self.recv_of(v)).unwrap_or(Recv::Unknown);
                                    let stmt = self.stmt_of(field.start_byte());
                                    self.out.push(RawRef::Method { name: self.ex.seg(field), recv, stmt });
                                }
                            }
                            if let Some(v) = value {
                                self.walk(v, false);
                            }
                        }
                        "identifier" | "scoped_identifier" => {
                            if !self.path(f, true) {
                                for c in children(f) {
                                    self.walk(c, false);
                                }
                            }
                        }
                        _ => self.walk(f, false),
                    }
                    if let Some(t) = turbofish {
                        self.walk(t, false);
                    }
                }
                if let Some(args) = node.child_by_field_name("arguments") {
                    self.walk(args, false);
                }
            }
            "field_expression" => {
                if let Some(v) = node.child_by_field_name("value") {
                    self.walk(v, false);
                }
            }
            "macro_invocation" => {
                let mac = node
                    .child_by_field_name("macro")
                    .and_then(|m| self.ex.flatten(m))
                    .and_then(|segs| segs.last().map(|s| s.text.clone()));
                for c in children(node) {
                    if c.kind() == "token_tree" {
                        self.format_strings(c, mac.as_deref());
                        self.token_tree(c);
                    }
                }
            }
            _ => {
                let name_id = if top
                    || kind.ends_with("_item")
                    || matches!(kind, "enum_variant" | "type_parameter" | "constrained_type_parameter"
                        | "shorthand_field_initializer" | "field_initializer" | "field_pattern"
                        | "type_binding" | "associated_type")
                {
                    node.child_by_field_name("name")
                        .or_else(|| node.child_by_field_name("left"))
                        .or_else(|| node.child_by_field_name("field"))
                        .map(|n| n.id())
                } else {
                    None
                };
                for c in children(node) {
                    if Some(c.id()) == name_id {
                        continue;
                    }
                    self.walk(c, false);
                }
            }
        }
    }

    /// Inline format arguments (`"{name}"`, `"{name:?}"`) refer to items in scope, but only in
    /// the format-string argument of the std formatting macros. Any other string literal is
    /// data and is never treated as a reference.
    fn format_strings(&mut self, tree: Node, mac: Option<&str>) {
        let kids: Vec<Node> = children(tree);
        let inner: &[Node] = if kids.len() >= 2 { &kids[1..kids.len() - 1] } else { &[] };
        if let Some(want) = mac.and_then(format_arg_index) {
            let mut arg = 0;
            let mut first_in_arg = true;
            for (idx, k) in inner.iter().enumerate() {
                if self.ex.text(*k) == "," {
                    arg += 1;
                    first_in_arg = true;
                    continue;
                }
                let alone = inner.get(idx + 1).map_or(true, |n| self.ex.text(*n) == ",");
                if arg == want && first_in_arg && alone && matches!(k.kind(), "string_literal" | "raw_string_literal") {
                    let lit = self.ex.text(*k);
                    for (off, name) in inline_format_names(lit) {
                        let start = k.start_byte() + off;
                        let seg = Seg { text: name.to_string(), start, end: start + name.len() };
                        let stmt = self.stmt_of(start);
                        let shadowed = self.shadowed(name, start);
                        self.out.push(RawRef::Path { segs: vec![seg], call: false, stmt, shadowed });
                    }
                }
                first_in_arg = false;
            }
        }
        for (idx, k) in inner.iter().enumerate() {
            if k.kind() == "token_tree" {
                let nested = if idx >= 2 && self.ex.text(inner[idx - 1]) == "!" && inner[idx - 2].kind() == "identifier" {
                    Some(self.ex.text(inner[idx - 2]))
                } else {
                    None
                };
                self.format_strings(*k, nested);
            }
        }
    }

    /// Macro arguments are not parsed as expressions by tree-sitter; scan the token stream.
    fn token_tree(&mut self, tree: Node) {
        let mut leaves = Vec::new();
        fn flat<'t>(n: Node<'t>, out: &mut Vec<Node<'t>>) {
            if n.child_count() == 0 || matches!(n.kind(), "string_literal" | "raw_string_literal" | "char_literal") {
                out.push(n);
            } else {
                for c in children(n) {
                    flat(c, out);
                }
            }
        }
        flat(tree, &mut leaves);
        let text = |n: &Node| self.ex.text(*n);
        let is_ident = |n: &Node| matches!(n.kind(), "identifier" | "crate" | "super" | "self" | "type_identifier");
        let mut i = 0;
        while i < leaves.len() {
            if !is_ident(&leaves[i]) {
                i += 1;
                continue;
            }
            let prev = if i > 0 { text(&leaves[i - 1]) } else { "" };
            let mut segs = vec![self.ex.seg(leaves[i])];
            let mut j = i + 1;
            while j + 1 < leaves.len() && text(&leaves[j]) == "::" && is_ident(&leaves[j + 1]) {
                segs.push(self.ex.seg(leaves[j + 1]));
                j += 2;
            }
            let next = leaves.get(j).map(|n| text(n)).unwrap_or("");
            let call = next == "(";
            let stmt = self.stmt_of(segs[0].start);
            if prev == "." {
                if call && segs.len() == 1 {
                    let recv = if i >= 2 && text(&leaves[i - 2]) == "self" && (i < 3 || text(&leaves[i - 3]) != ".") {
                        Recv::SelfType
                    } else if i >= 2 && leaves[i - 2].kind() == "identifier" && (i < 3 || text(&leaves[i - 3]) != ".") {
                        self.env.get(text(&leaves[i - 2])).cloned().unwrap_or(Recv::Unknown)
                    } else {
                        Recv::Unknown
                    };
                    self.out.push(RawRef::Method { name: segs.remove(0), recv, stmt });
                }
            } else {
                let single = segs.len() == 1;
                let first = segs[0].text.clone();
                let skip = single
                    && (matches!(first.as_str(), "self" | "crate" | "super" | "Self")
                        || next == ":" // struct field initialiser or named format argument
                        || next == "!");
                if !skip {
                    let shadowed = self.shadowed(&first, segs[0].start);
                    self.out.push(RawRef::Path { segs, call, stmt, shadowed });
                }
            }
            i = j;
        }
    }
}
