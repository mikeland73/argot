//! No-op contract attributes for Argot (rust-subset prototype).
//!
//! The attributes do not change behaviour. Each one leaves a *marker* the typed
//! checker can find after macro expansion:
//!
//! * on a `fn`: a nested `const __ARGOT_<KIND>_<n>: &str = "<expr text>";` as the
//!   first statement of the body (a nested item; it generates no code);
//! * on a `struct` with `#[invariant]`: a sibling
//!   `const __ARGOT_INVARIANT_<Struct>: &str = "<expr text>";`.
//!
//! Forging a marker by hand only adds obligations, so markers need no protection.

extern crate proc_macro;
use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

fn err(msg: &str) -> TokenStream {
    format!("compile_error!({:?});", msg).parse().unwrap()
}

/// Number of markers of this kind already present at the start of a body.
fn count_markers(body: &TokenStream, kind: &str) -> usize {
    let prefix = format!("__ARGOT_{}_", kind);
    body.clone()
        .into_iter()
        .filter(|t| matches!(t, TokenTree::Ident(i) if i.to_string().starts_with(&prefix)))
        .count()
}

fn marker(kind: &str, n: usize, text: &str) -> Vec<TokenTree> {
    let sp = Span::call_site();
    let mut v: Vec<TokenTree> = Vec::new();
    // #[allow(dead_code)] const __ARGOT_KIND_n: &str = "text";
    let allow: TokenStream = "#[allow(dead_code, non_upper_case_globals)]".parse().unwrap();
    v.extend(allow);
    v.push(TokenTree::Ident(Ident::new("const", sp)));
    v.push(TokenTree::Ident(Ident::new(&format!("__ARGOT_{}_{}", kind, n), sp)));
    v.push(TokenTree::Punct(Punct::new(':', Spacing::Alone)));
    v.push(TokenTree::Punct(Punct::new('&', Spacing::Alone)));
    v.push(TokenTree::Ident(Ident::new("str", sp)));
    v.push(TokenTree::Punct(Punct::new('=', Spacing::Alone)));
    v.push(TokenTree::Literal(Literal::string(text)));
    v.push(TokenTree::Punct(Punct::new(';', Spacing::Alone)));
    v
}

fn is_fn_item(tokens: &[TokenTree]) -> bool {
    tokens.iter().any(|t| matches!(t, TokenTree::Ident(i) if i.to_string() == "fn"))
        && !tokens.iter().any(|t| matches!(t, TokenTree::Ident(i) if i.to_string() == "struct" || i.to_string() == "enum" || i.to_string() == "impl"))
}

fn mark_fn(kind: &str, attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut tokens: Vec<TokenTree> = item.into_iter().collect();
    if !is_fn_item(&tokens) {
        return err(&format!("#[{}] applies to fn definitions only", kind.to_lowercase()));
    }
    match tokens.pop() {
        Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => {
            let n = count_markers(&g.stream(), kind);
            let mut body: Vec<TokenTree> = marker(kind, n, &attr.to_string());
            body.extend(g.stream());
            let mut ng = Group::new(Delimiter::Brace, body.into_iter().collect());
            ng.set_span(g.span());
            tokens.push(TokenTree::Group(ng));
            tokens.into_iter().collect()
        }
        // A trait method declaration without a body: nothing to mark.
        Some(other) => {
            tokens.push(other);
            tokens.into_iter().collect()
        }
        None => TokenStream::new(),
    }
}

/// `#[requires(expr)]`: precondition (recorded; not executed in this prototype).
#[proc_macro_attribute]
pub fn requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    mark_fn("REQUIRES", attr, item)
}

/// `#[ensures(expr)]`: postcondition over `result` and `old(..)` (recorded only).
#[proc_macro_attribute]
pub fn ensures(attr: TokenStream, item: TokenStream) -> TokenStream {
    mark_fn("ENSURES", attr, item)
}

/// `#[law]`: a property function `fn(inputs) -> bool` (recorded only).
#[proc_macro_attribute]
pub fn law(attr: TokenStream, item: TokenStream) -> TokenStream {
    mark_fn("LAW", attr, item)
}

/// `#[no_trap]`: trap-freedom is an obligation, discharged syntactically by the checker.
#[proc_macro_attribute]
pub fn no_trap(attr: TokenStream, item: TokenStream) -> TokenStream {
    mark_fn("NOTRAP", attr, item)
}

/// `#[parser]`: the only kind of function `Untrusted::parse` accepts; implies `no_trap`.
#[proc_macro_attribute]
pub fn parser(attr: TokenStream, item: TokenStream) -> TokenStream {
    mark_fn("PARSER", attr, item)
}

/// `#[invariant(expr)]` on a struct: fields may be written, and the struct built,
/// only inside its own `impl` (INV001).
#[proc_macro_attribute]
pub fn invariant(attr: TokenStream, item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = item.clone().into_iter().collect();
    let mut name: Option<Ident> = None;
    let mut generic = false;
    for (i, t) in tokens.iter().enumerate() {
        if let TokenTree::Ident(id) = t {
            if id.to_string() == "struct" {
                if let Some(TokenTree::Ident(n)) = tokens.get(i + 1) {
                    name = Some(n.clone());
                    if let Some(TokenTree::Punct(p)) = tokens.get(i + 2) {
                        generic = p.as_char() == '<';
                    }
                }
                break;
            }
        }
    }
    let Some(name) = name else {
        return err("#[invariant] applies to struct definitions only");
    };
    if generic {
        return err("#[invariant] on a generic struct is not supported by this prototype");
    }
    let mut out: TokenStream = item;
    let imp: TokenStream = format!(
        "#[allow(dead_code, non_upper_case_globals)] const __ARGOT_INVARIANT_{}: &str = {:?};",
        name,
        attr.to_string()
    )
    .parse()
    .unwrap();
    out.extend(imp);
    out
}
