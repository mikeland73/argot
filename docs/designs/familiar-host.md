# Argot design: familiarity-max hosted dialect (Rust base), revision 2

Grounded in `docs/research.md` (cited as R§n). Nothing here has been compiled or tokenized.

## 1. Thesis

Familiarity dominates accuracy and alien syntax collapses it (R§2), so Argot's surface is a strict subset of Rust: every Argot definition is accepted by `rustc` unchanged. Guarantees come from what is removed, a small std of unforgeable capability and label types, and a **typed** checker that admits only allowlisted, spec-carrying operations. Novelty lives in the checker and the agent interface (R§2 implication 1).

**The bet:** a Rust subset gets host-level first-try accuracy, and the restrictions remove enough repair loops (where the tokens go, R§2, R§4.3) to beat full Rust with good tooling and any novel-syntax candidate on total session tokens. Programs are not shorter than Rust; the bet rests on loop count alone.

**Why Rust.** It is the only mainstream host whose type system already yields memory safety and `Send`/`Sync` race freedom (R§3). 94% of LLM compile errors are type errors, and Rust's 1.1–1.7x token penalty comes from recovery loops (R§2), which the restriction targets.

## 2. Core semantics

**Data model.** Structs, enums, generics with trait bounds, owned std types (`Vec`, `String`, `Option`, `Result`, `BTreeMap`, `VecDeque`). Values are owned: Hylo-style value semantics in Rust spelling.

**Removed:**

| Removed | Why |
|---|---|
| Lifetime annotations; references in struct fields. A reference may be returned only where Rust elision applies (`&self` or one reference parameter) | Lifetime fights are the token sink; borrow checking stays function-local; accessors stay idiomatic |
| `unsafe`, `extern`, raw pointers, `Rc`, `Arc`, `RefCell`, `Mutex`, atomics, statics, `thread_local` | Trusted base; no shared mutable state, no hidden channels |
| `std::fs`, `net`, `env`, `process`, `time`, `thread`, `HashMap` | No ambient authority; determinism |
| User `impl Drop`; `dyn`; user macros; `async`; closures returned or stored in fields; `catch_unwind` | No invisible effect points; static call graph |
| Any std item not on the typed allowlist (`leak`, `forget`, `{:p}`, `size_of`, ...) | See below |

**Rules that carry the guarantees:**

1. **Typed allowlist.** The checker runs after type checking and resolves every call, operator and format trait to its definition. Only allowlisted items are legal (`STD001` otherwise, naming the nearest allowed item). Each entry records its effect: `pure`, `trap(kind)` or a capability.
2. **Trap is an effect.** Indexing, `+ - * /`, slicing and `unwrap` are legal and trap deterministically (overflow checks always on, no unwinding, no recovery). Each function's derived trap set is shown. `#[no_trap]` makes trap-freedom an obligation, discharged syntactically (only `get`, `checked_*`, `saturating_*`, other `no_trap` functions, no recursion) or, later, by SMT. Resource exhaustion (memory, stack) is always possible and reported separately.
3. **Effects are computed over the typed call graph, not read off the signature.** The effect of `f` is the capabilities it uses, transitively. Type parameters and `impl Fn` parameters contribute `latent(T)`, resolved at each call site from the concrete type or the closure's captures. A function pointer cannot capture and there are no globals, so calling one adds only the capabilities in its arguments.
4. **Sealed labels.** `Secret<T, P>` has no `Display`, `Debug`, `Eq` or accessor. Its eliminators are `map(fn(&T) -> U) -> Secret<U, P>`, taking a non-capturing function pointer to a `no_trap` function, and `declassify(&Declass<P>)`, scoped to policy type `P`. `Untrusted<T>::parse` takes a function pointer to a `#[parser]` function, which must be `no_trap`.
5. **Parallelism.** `par_map(items, f)` is the only concurrency and requires `F: Sync`. Write and nondeterministic capabilities (`Dir`, `Net`, `Clock`, `Declass`) are `!Sync`; `DirRead` and `TableRead` are `Sync`. `rustc` therefore rejects any task that captures them.
6. **Invariant privacy.** Fields of a struct with `#[invariant]` may be written, and the struct constructed, only inside its own `impl` (`INV001`). The invariant is an obligation at every exit of a function that constructs it or takes `&mut self`.

**Guarantees:**

| | WHAT | HOW | Trusted base |
|---|---|---|---|
| **Memory safety** | No use-after-free, double free, out-of-bounds or uninitialised read. No cycles; no leak API. Bounds and overflow trap unless `no_trap`. | `rustc` ownership; typed allowlist | `rustc`, typed checker, `unsafe` in `argot_std` |
| **Data-race freedom** | No conflicting concurrent access; `par_map` results are schedule-independent | Rule 5, order-preserving `par_map`, no interior mutability, no pointer formatting | Above plus `par_map` |
| **Security** | (a) A call's authority is exactly its computed effect set, bounded by capabilities reachable from its arguments. (b) Noninterference for `Secret<T, P>`, modulo `Declass<P>` sites, timing, termination and resource exhaustion. | (a) Rules 1 and 3, no `Drop`. (b) Rule 4: the only code that sees a secret is a capture-free, trap-free pure function whose result is re-wrapped. | Above; WASM component imports equal to `main`'s capabilities as defence in depth |

`Untrusted` is an audit surface, not a theorem: it guarantees that raw input is consumed only at named, trap-free parsers, which `argot query parsers` lists.

**Verification layer.** Contracts (`#[requires]`, `#[ensures]`, `#[invariant]`, `#[law]`, with `old()` and `result`) are opt-in. In v0 they are property-tested with counterexamples and never compiled into production assertions. In v1, obligations in quantifier-free linear arithmetic go to SMT under a deterministic resource limit, cached by hash(definition + dependency signatures). Reports say `proved`, `tested` or `unspecified` and never conflate them. This departs from R§2 implication 5 for v0: Verus-shaped proving scores 44% and compositional proofs about 7% (R§2), so mandatory proofs would add the loops the bet removes.

## 3. Surface

**Grammar.** Rust minus the removed productions:

```
item  := attr* (struct | enum | fn | const)
fn    := "fn" name generics? "(" params ")" ("->" type)? block
attr  := "#[" ("requires"|"ensures"|"invariant") "(" expr ")" "]"
       | "#[" ("law"|"no_trap"|"parser") "]"
```

Methods are separate definitions addressed `Type.method`; `impl` blocks appear only in rendered views.

**Lexical choices.** Rust's lexemes unchanged: ASCII, common tokens, zero learning cost (R§2 glyph finding). Meaningful identifiers are mandatory. Std names are kept.

**Canonical form.** Liberal in, canonical out: one statement per line, no indentation, fixed attribute order. Expected saving is under 10% on this style of code; the 25% in R§2 is for stripping normally formatted input.

**Namespace.** Flat, with dotted prefixes (`Ring.push`, `http.parse_request`) as the only hierarchy.

**Spec.** A one-page delta (the removed list and six rules) plus a queryable allowlist: `argot std Vec` lists allowed methods with effects. The allowlist is hundreds of entries and is never ingested whole (context rot, R§2).

**Why this is a distinct agent-only language.** The spec, guarantees and checker are Argot's own; none of the three guarantees holds for Rust. Source is a definition store, not files.

## 4. Agent interface

**Full picture.**
- `argot view --sigs [--prefix p]`: signatures with contracts, computed effects (`latent` shown) and trap sets. Without a prefix it prints one line per prefix with counts.
- `argot view f --deps 1`: a body plus the signatures and effect summaries of what it uses. Always sufficient to check `f`.
- `argot view --coverage`: per definition, `proved` / `tested` / `unspecified` and trap set, so what is not guaranteed is visible (R§4.1).
- `argot query callers | effects | wiring | parsers | flows`. `wiring` is the capability graph from `main`. `flows --from User.pw_hash` lists the `declassify` sites for its policy; by rule 4 there is no other path.

**Edit model.** `argot put Ring.push@hash` takes one definition on stdin. No text matching (R§2 edit-failure finding); a stale hash is rejected. The reply lists diagnostics for it and for dependents whose obligations changed.

**Diagnostics.** Line-oriented text with stable codes and raw code blocks; not JSON, because wrapping code in JSON hurts (R§2). `rustc` help lines that point outside the subset ("add a lifetime", "use `Arc`") are dropped and replaced by the Argot rewrite. If the same code recurs on a definition after a fix, the reply says so and offers a different rewrite (R§2 oscillation finding).

```
E CONC003 count_words@a41f 2:13
have: let total = Arc::new(Mutex::new(BTreeMap::new()));
rule: no shared mutable state; tasks return values, the parent merges (rule 5)
fix 1/1 replaces 2:1-8:2
let parts = par_map(names, |name| dir.read_to_string(name).map(|t| word_counts(&t)));
let mut total = BTreeMap::new();
for p in parts { total = merge(total, p?); }
apply: argot fix CONC003@a41f#1
```

**Latency target.** Typed check under 100 ms p95 per definition in the eventual in-house checker; the prototype takes seconds. SMT under 1 s, deterministic, cached.

## 5. Examples

**E1: ring buffer**

```rust
#[invariant(self.buf.len() > 0 && self.len <= self.buf.len() && self.head < self.buf.len())]
struct Ring { buf: Vec<u64>, head: usize, len: usize }
impl Ring {
#[requires(cap > 0)]
#[ensures(result.len == 0 && result.buf.len() == cap)]
fn new(cap: usize) -> Ring { Ring { buf: vec![0; cap], head: 0, len: 0 } }
#[ensures(result == (old(self.len) < self.buf.len()))]
#[ensures(self.len == old(self.len) + (result as usize))]
fn push(&mut self, v: u64) -> bool {
if self.len == self.buf.len() { return false; }
let mut i = self.head + self.len;
if i >= self.buf.len() { i -= self.buf.len(); }
self.buf[i] = v;
self.len += 1;
true
}
#[ensures(result.is_some() == (old(self.len) > 0))]
fn pop(&mut self) -> Option<u64> {
if self.len == 0 { return None; }
let v = self.buf[self.head];
self.head += 1;
if self.head == self.buf.len() { self.head = 0; }
self.len -= 1;
Some(v)
}
}
#[law]
fn fifo(ops: Vec<Option<u64>>) -> bool {
let mut r = Ring::new(8);
let mut m = VecDeque::new();
for op in ops {
match op {
Some(v) => { if r.push(v) { m.push_back(v); } }
None => { if r.pop() != m.pop_front() { return false; } }
}
}
true
}
```

v0 coverage: `Ring.push contracts=tested trap=index,overflow`; same for `pop`; `fifo` tested. `Ring { buf: vec![], .. }` outside `Ring.*` is `INV001`. Adding `#[no_trap]` is discharged in v1 by SMT from the invariant (the wrap uses subtraction, not `%`, to stay linear), or today by rewriting to `get_mut` and `checked_add`.

**E2: parallel word count**

```rust
fn word_counts(text: &str) -> BTreeMap<String, u64> {
let mut m = BTreeMap::new();
for w in text.split_whitespace() { let c = m.entry(w.to_string()).or_insert(0); *c = c.saturating_add(1); }
m
}
fn merge(mut a: BTreeMap<String, u64>, b: BTreeMap<String, u64>) -> BTreeMap<String, u64> {
for (k, n) in b { let c = a.entry(k).or_insert(0); *c = c.saturating_add(n); }
a
}
fn count_words(dir: &DirRead, names: &[String]) -> Result<BTreeMap<String, u64>, IoError> {
let parts = par_map(names, |name| dir.read_to_string(name).map(|t| word_counts(&t)));
let mut total = BTreeMap::new();
for p in parts { total = merge(total, p?); }
Ok(total)
}
```

Computed: `count_words: {fs.read(dir)}`, no traps; the other two are pure. `DirRead` is `Sync`, so the capture is legal. Capturing `&Dir` or `&Net` fails `F: Sync` and is reported as `CONC004`. Order-preserving `par_map` plus ordered maps make the result deterministic.

**E3: handler**

```rust
struct Auth;
struct User { id: u64, name: String, pw_hash: Secret<String, Auth> }
struct Request { user_id: u64 }
struct Response { status: u16, body: String }
#[parser]
fn parse_request(b: &[u8]) -> Option<Request> {
let rest = b.strip_prefix(b"GET /user/")?;
if rest.is_empty() { return None; }
let mut id: u64 = 0;
for c in rest {
if !c.is_ascii_digit() { return None; }
id = id.checked_mul(10)?.checked_add(u64::from(c.wrapping_sub(b'0')))?;
}
Some(Request { user_id: id })
}
fn handle(raw: Untrusted<Vec<u8>>, users: &TableRead<u64, User>) -> Response {
let req = match raw.parse(parse_request) {
Some(r) => r,
None => return Response { status: 400, body: String::new() },
};
match users.get(&req.user_id) {
Some(u) => Response { status: 200, body: format!("{} {}", u.id, u.name) },
None => Response { status: 404, body: String::new() },
}
}
```

Checker output: `effects(handle) = {table.read(users)}`, `trap = none`. `parse_request` is syntactically `no_trap`, so hostile input cannot crash the handler. `flows --from User.pw_hash` returns no sites: no `Declass<Auth>` is reachable. `format!("{}", u.pw_hash)` is `SEC002`. The reviewer's exploit `u.pw_hash.map(|h| body.push_str(h))` is `SEC001`: a capturing closure is not a function pointer, and `rustc` rejects it too.

## 6. Prototype plan (3–4 days)

1. **Typed checker** as a `rustc` lint driver (Dylint-style): resolved-item allowlist of about 150 entries with effects, trap and effect computation over the call graph, closure-capture and invariant-privacy rules, Argot codes with rewrites for the 15 commonest banned idioms.
2. **`argot_std`**: capabilities with the `Sync` split, `Secret<T, P>`, `Declass<P>`, `Untrusted`, `par_map` over `std::thread::scope`, `TableRead`, no-op contract attributes.
3. **Store and CLI**: `view --sigs/--deps/--coverage`, per-method `put`, `fix`, `query effects/wiring/parsers/flows`.
4. **Diagnostic rewriter**: `cargo check` output to Argot text, suppressing out-of-subset suggestions.
5. **Contracts as property tests** with counterexamples.

Stubbed: SMT entirely, the fast in-house checker (accept seconds), WASM build, proof caching.

## 7. Weaknesses and falsification

- **Negative transfer.** The Rust prior emits banned idioms; near-miss distractors are the worst case for context rot (R§2). Main risk.
- **"Just a Clippy config."** Still the null hypothesis; arm (a′) measures it.
- **Traps are not proofs.** v0 proves little beyond what the type system gives; functional properties are tested.
- **Expressiveness.** No shared-state concurrency (caches, pools) and no pointer graphs without indices.
- **Large trusted base.** `rustc`, the typed checker and the allowlist's effect labels; no proof-carrying certificate (R§3).
- **Coarse information flow.** Policy-scoped but still a hole at `Declass`; timing, termination and resource channels remain. `Untrusted` is audit only.
- **Rust verbosity.** No grammar savings (R§2).

**Falsifying experiment.** Same task suite (E1–E3 plus about 20 held-out tasks, seeded with caches, pools and graphs), same model and loop budget, four arms: (a) full Rust with cargo and clippy; (a′) Rust files with the Argot checker and `argot_std` but no store or CLI; (b) Argot; (c) the novel-syntax candidates. Measure first-attempt pass rate, repair loops, total session tokens, and escaped violations against an exploit suite built from review items S1–S7. The bet is falsified if any holds:
- (a′) does not cut loops or session tokens by at least 20% against (a): the restriction adds nothing.
- (b) does not beat (a′) by at least 10%: the store and CLI add nothing.
- Banned-idiom diagnostics exceed about 30% of all diagnostics after loop 3.
- Any exploit in the suite is accepted.
- A novel candidate matches (b)'s first-attempt pass rate within 5 points with stronger guarantees.

## 8. Changes from review

**Accepted**
- **S1:** label eliminators take non-capturing, trap-free function pointers (rule 4).
- **S2:** effects computed on the typed call graph with `latent` parameters; user `Drop`, returned closures and stored closures banned (rule 3).
- **S3:** `par_map` requires `Sync` and write capabilities are `!Sync`, so `rustc` enforces it (rule 5). `scope` dropped.
- **S4:** the `syn` lint is replaced by a typed, effect-carrying allowlist (rule 1).
- **S5:** `Declass<P>` and `Secret<T, P>` are policy-scoped; the `Untrusted` claim is narrowed to an audit surface.
- **S6:** invariant privacy (rule 6).
- **S7:** trap is a tracked effect; contracts are never production assertions; resource exhaustion is listed as a residual.
- **Ergonomics:** proofs opt-in with trapping defaults; elided reference returns allowed; per-method `put`; queryable std spec; out-of-subset `rustc` hints suppressed; canonical-form saving restated as under 10%; `#[law]` grammar, the undefined helper and `VecDeque` fixed.
- **Prototype:** SMT dropped from v0; arm (a′), exploit suite and harder held-out tasks added.
- **Full picture:** coverage, wiring and prefix views; effects based on use, so a bundled `Ctx` no longer collapses them.

**Rejected or modified**
- **"`flows` must be a real taint pass."** With sealed eliminators a secret has no path except through `declassify`, so listing reachable `Declass<P>` sites is sound and cheaper. Tracking values after declassification is out of scope.
- **"Parsers must return a non-byte validated type."** Rejected as a rule: a wrapper struct defeats it and legitimate parsers return strings. Replaced by `#[parser]`, mandatory `no_trap` and the audit listing.
- **A separate `ParSafe` marker.** Reusing `Sync` gives the same rule with no new concept, enforced by `rustc`.
- **A `Pure` marker bound.** Rejected in favour of `latent` effects, which need no annotation.