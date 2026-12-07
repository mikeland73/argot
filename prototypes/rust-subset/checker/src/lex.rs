//! Lexical pass: removed productions that are visible as keywords or attributes.
//!
//! Runs on the raw source with `rustc_lexer` before `rustc` is invoked, so its
//! codes are reported even when the program does not type-check. It is sound
//! for keywords (a keyword cannot be renamed, and user macros are banned, so
//! the token stream is the program). Everything that can be reached through a
//! renamed import or inference is re-checked by the typed pass.

use rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};

pub struct LexDiag {
    pub code: &'static str,
    pub offset: usize,
    pub rule: String,
    pub hint: String,
}

/// Attributes an Argot definition may carry.
pub const ALLOWED_ATTRS: &[&str] = &[
    "derive", "doc", "allow", "warn", "deny", "test", "inline", "must_use", "cfg", "requires",
    "ensures", "invariant", "law", "no_trap", "parser",
];

/// Derives whose expansion the typed pass knows how to check.
pub const ALLOWED_DERIVES: &[&str] =
    &["Clone", "Copy", "Debug", "PartialEq", "Eq", "PartialOrd", "Ord", "Default"];

/// Macros that may be invoked. The typed pass re-checks the *definition* of every
/// macro that actually expanded, so renaming an import does not get past this.
pub const ALLOWED_MACROS: &[&str] = &[
    "vec", "format", "assert", "assert_eq", "assert_ne", "panic", "unreachable", "todo",
    "unimplemented", "matches", "write", "writeln",
];

/// Keywords that can legally precede a prefix `!` (so `if !(a)` is not a macro call).
const KEYWORDS: &[&str] = &[
    "if", "while", "return", "in", "match", "else", "break", "continue", "let", "mut", "move", "ref",
    "as", "loop", "for", "where", "yield", "true", "false", "fn", "struct", "enum", "impl", "use", "const",
];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Tok<'a> {
    kind: TokenKind,
    text: &'a str,
    offset: usize,
}

/// Tokens of a fragment of source (a definition's text). Not for whole files:
/// see [`file_tokens`].
pub fn significant_tokens(src: &str) -> Vec<(TokenKind, &str, usize)> {
    tokens_from(src, 0, FrontmatterAllowed::No)
}

fn tokens_from(src: &str, start: usize, fm: FrontmatterAllowed) -> Vec<(TokenKind, &str, usize)> {
    let mut out = Vec::new();
    let mut pos = start;
    for t in tokenize(&src[start..], fm) {
        let len = t.len as usize;
        let text = &src[pos..pos + len];
        match t.kind {
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. } => {}
            k => out.push((k, text, pos)),
        }
        pos += len;
    }
    out
}

/// What rustc removes from the crate root file before it lexes it, each of
/// which makes rustc's token stream differ from a plain `tokenize` of the file:
/// a UTF-8 byte order mark, a shebang line, a frontmatter block. None is in the
/// subset; each is reported, and the tokens returned are the ones rustc sees
/// (same preprocessing, in the same order, as `rustc_parse::lexer`), so the
/// other lexical checks still run on the real program.
pub fn file_tokens(src: &str) -> (Vec<(TokenKind, &str, usize)>, Vec<LexDiag>) {
    let mut diags = Vec::new();
    let mut start = 0usize;
    let mut removed = |offset: usize, what: &str| {
        diags.push(LexDiag {
            code: "SUB018",
            offset,
            rule: format!(
                "{} is removed: rustc strips it before lexing, so the text the checker reads would not be the program rustc builds",
                what
            ),
            hint: "delete it; the file must start with the program text".to_string(),
        });
    };
    if src.starts_with('\u{feff}') {
        removed(0, "a byte order mark");
        start = '\u{feff}'.len_utf8();
    }
    if let Some(n) = rustc_lexer::strip_shebang(&src[start..]) {
        removed(start, "a shebang line (`#!...`)");
        start += n;
    }
    let toks = tokens_from(src, start, FrontmatterAllowed::Yes);
    for (k, _, off) in &toks {
        if matches!(k, TokenKind::Frontmatter { .. }) {
            removed(*off, "a frontmatter block (`---`)");
        }
    }
    (toks, diags)
}

/// Offsets at which rustc can start a token of the crate root file.
pub fn token_starts(src: &str) -> std::collections::HashSet<usize> {
    file_tokens(src).0.into_iter().map(|t| t.2).collect()
}

pub fn lex_check(src: &str) -> Vec<LexDiag> {
    let (raw, mut out) = file_tokens(src);
    let toks: Vec<Tok> = raw.into_iter().map(|(kind, text, offset)| Tok { kind, text, offset }).collect();
    let mut push = |code: &'static str, offset: usize, rule: &str, hint: &str| {
        out.push(LexDiag { code, offset, rule: rule.to_string(), hint: hint.to_string() });
    };
    let is_ident = |t: Option<&Tok>, s: &str| matches!(t, Some(t) if t.kind == TokenKind::Ident && t.text == s);
    let kind_at = |i: usize| toks.get(i).map(|t| t.kind);

    let mut i = 0usize;
    while i < toks.len() {
        let t = toks[i];
        let prev = if i > 0 { toks.get(i - 1) } else { None };
        let next = toks.get(i + 1);
        match t.kind {
            // `r#env!(..)` is `env!(..)`, and `r#name` could stand in for any name the
            // checks below look for. Nothing in the dialect needs raw identifiers.
            TokenKind::RawIdent | TokenKind::RawLifetime => push(
                "SUB017",
                t.offset,
                "raw identifiers and raw lifetimes (`r#name`) are removed",
                "rename the item so that it is not a keyword",
            ),
            TokenKind::Ident => match t.text {
                "unsafe" => push(
                    "SUB001",
                    t.offset,
                    "`unsafe` is removed; the trusted base is rustc, the checker and argot_std only",
                    "use the safe std operation; indexing and arithmetic trap deterministically",
                ),
                "extern" => push(
                    "SUB002",
                    t.offset,
                    "`extern` is removed: no FFI, no foreign ABI, no extern crates",
                    "take the capability you need as a parameter (Dir, Net, Clock, Table)",
                ),
                "static" => push(
                    "SUB004",
                    t.offset,
                    "statics are removed: there is no global state",
                    "use `const` for constants; pass state as a parameter and return the new value",
                ),
                "dyn" => push(
                    "SUB007",
                    t.offset,
                    "`dyn` is removed: the call graph is static",
                    "use an enum with a match, or a generic parameter `T: Trait`",
                ),
                "async" | "await" => push(
                    "SUB009",
                    t.offset,
                    "`async`/`await` are removed: par_map is the only concurrency",
                    "write the function synchronously; use par_map(items, f) for parallel work",
                ),
                "union" if matches!(next, Some(n) if n.kind == TokenKind::Ident) && kind_at(i + 2) == Some(TokenKind::OpenBrace) => {
                    push("SUB015", t.offset, "`union` is removed", "use an enum")
                }
                "mod" if matches!(next, Some(n) if n.kind == TokenKind::Ident) && kind_at(i + 2) == Some(TokenKind::Semi) => {
                    push(
                        "SUB016",
                        t.offset,
                        "out-of-line modules are removed: a crate is one source file in this prototype",
                        "inline the module: mod name { ... }",
                    )
                }
                name if matches!(next, Some(n) if n.kind == TokenKind::Bang)
                    && !KEYWORDS.contains(&name)
                    && (matches!(
                        kind_at(i + 2),
                        Some(TokenKind::OpenParen | TokenKind::OpenBracket | TokenKind::OpenBrace)
                    ) || (name == "macro_rules" && kind_at(i + 2) == Some(TokenKind::Ident))) =>
                {
                    if name == "macro_rules" {
                        push(
                            "SUB008",
                            t.offset,
                            "user macros are removed: no invisible effect points",
                            "write a function (generic if needed) instead of a macro",
                        );
                    } else if name == "thread_local" {
                        push(
                            "SUB005",
                            t.offset,
                            "`thread_local!` is removed: there is no global or per-thread state",
                            "pass state as a parameter and return the new value",
                        );
                    } else if matches!(name, "println" | "print" | "eprintln" | "eprint" | "dbg") {
                        push(
                            "AMB001",
                            t.offset,
                            &format!("`{}!` writes to ambient stdout/stderr; there is no ambient authority (rule 3)", name),
                            "take `console: &Console` as a parameter and call console.println(&format!(..))",
                        );
                    } else if !ALLOWED_MACROS.contains(&name) {
                        push(
                            "STD002",
                            t.offset,
                            &format!("macro `{}!` is not on the allowlist (rule 1)", name),
                            &format!("allowed macros: {}", ALLOWED_MACROS.join(", ")),
                        );
                    }
                }
                _ => {}
            },
            TokenKind::Star if is_ident(next, "const") || is_ident(next, "mut") => {
                // `*mut T` / `*const T`. (`*mut` cannot start an expression.)
                push(
                    "SUB003",
                    t.offset,
                    "raw pointers are removed",
                    "use a reference, an owned value, or an index into a Vec",
                );
            }
            TokenKind::And if is_ident(next, "raw") && (is_ident(toks.get(i + 2), "const") || is_ident(toks.get(i + 2), "mut")) => {
                push("SUB003", t.offset, "raw pointers are removed", "use a reference `&x` or `&mut x`");
            }
            TokenKind::Lifetime { .. } => {
                let is_label_def = matches!(next, Some(n) if n.kind == TokenKind::Colon)
                    && (is_ident(toks.get(i + 2), "loop")
                        || is_ident(toks.get(i + 2), "while")
                        || is_ident(toks.get(i + 2), "for")
                        || kind_at(i + 2) == Some(TokenKind::OpenBrace));
                let is_label_use = is_ident(prev, "break") || is_ident(prev, "continue");
                if !is_label_def && !is_label_use {
                    push(
                        "SUB011",
                        t.offset,
                        &format!("explicit lifetime `{}` is removed; only elided lifetimes are legal", t.text),
                        "return an owned value (clone), or restructure so elision applies (`&self` or one reference parameter)",
                    );
                }
            }
            TokenKind::Pound => {
                // #[name ...] or #![name ...]
                let mut j = i + 1;
                let inner = kind_at(j) == Some(TokenKind::Bang);
                if inner {
                    j += 1;
                }
                if kind_at(j) == Some(TokenKind::OpenBracket) {
                    let name_tok = toks.get(j + 1).copied();
                    let name = name_tok.map(|t| t.text).unwrap_or("");
                    let after = kind_at(j + 2);
                    let is_path = after == Some(TokenKind::Colon);
                    let ok_name = matches!(name_tok, Some(n) if n.kind == TokenKind::Ident)
                        && ALLOWED_ATTRS.contains(&name)
                        && !is_path;
                    let inner_ok = !inner || matches!(name, "allow" | "warn" | "deny" | "doc");
                    if !ok_name || !inner_ok {
                        push(
                            "SUB014",
                            t.offset,
                            &format!("attribute `{}` is not in the subset", if is_path { "<path>" } else { name }),
                            &format!("allowed attributes: {}", ALLOWED_ATTRS.join(", ")),
                        );
                    } else if name == "cfg" {
                        // Only the exact form #[cfg(test)].
                        let exact = kind_at(j + 2) == Some(TokenKind::OpenParen)
                            && is_ident(toks.get(j + 3), "test")
                            && kind_at(j + 4) == Some(TokenKind::CloseParen)
                            && kind_at(j + 5) == Some(TokenKind::CloseBracket);
                        if !exact {
                            push(
                                "SUB014",
                                t.offset,
                                "conditional compilation is removed except `#[cfg(test)]`: the checked program must be the built program",
                                "delete the cfg attribute",
                            );
                        }
                    } else if name == "derive" {
                        let mut k = j + 3;
                        while k < toks.len() && toks[k].kind != TokenKind::CloseParen {
                            if toks[k].kind == TokenKind::Ident && !ALLOWED_DERIVES.contains(&toks[k].text) {
                                push(
                                    "SUB014",
                                    toks[k].offset,
                                    &format!("derive `{}` is not in the subset", toks[k].text),
                                    &format!("allowed derives: {}", ALLOWED_DERIVES.join(", ")),
                                );
                            }
                            if toks[k].kind == TokenKind::Colon {
                                push("SUB014", toks[k].offset, "derive paths are not in the subset", "name the derive directly");
                            }
                            k += 1;
                        }
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// Text of the contract attributes in a definition's source, in order:
/// `(kind, expression text)`.
pub fn contracts_in(src: &str) -> Vec<(String, String)> {
    let toks = significant_tokens(src);
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 < toks.len() {
        if toks[i].0 == TokenKind::Pound && toks[i + 1].0 == TokenKind::OpenBracket && toks[i + 2].0 == TokenKind::Ident {
            let name = toks[i + 2].1;
            if matches!(name, "requires" | "ensures" | "invariant") {
                // find matching close bracket
                let mut depth = 0i32;
                let mut j = i + 1;
                while j < toks.len() {
                    match toks[j].0 {
                        TokenKind::OpenBracket => depth += 1,
                        TokenKind::CloseBracket => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if j < toks.len() && i + 4 < j {
                    let lo = toks[i + 4].2;
                    let hi = toks[j - 1].2;
                    if lo <= hi {
                        out.push((name.to_string(), src[lo..hi].trim().to_string()));
                    }
                }
                i = j;
            } else if matches!(name, "law" | "no_trap" | "parser") {
                out.push((name.to_string(), String::new()));
            }
        }
        i += 1;
    }
    out
}
