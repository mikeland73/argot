# Argot, candidate A (revised): value-first text language

## 1. Thesis

Argot looks like a small Rust/Swift hybrid, because the research ranks "look mainstream" first and puts novelty in the checker and interface. It has no references, lifetimes, globals, closures or ambient authority. Memory safety, race freedom, capability confinement, secret confinement and contracts are each decided from one definition plus the persisted interfaces of what it calls.

**The bet:** removing aliasing makes every guarantee local and nearly annotation-free, so an agent with a short spec and no training data needs fewer repair loops and session tokens than in verified Rust (Verus), at equal assurance, and not many more than in plain Rust.

## 2. Core semantics

**Data model.** Everything is a value: integers, `Bool`, `Str`, `Bytes`, structs, enums, `List[T]`, `Map[K,V]` (key-ordered), `Option`, `Result`. Parameters are read-only by default, `mut` (in-out, `&x` at the call site, as in Swift), or `own`. Graphs are index arenas: a `List` plus element refinements (below).

**Exclusivity.** A `mut` argument may not overlap any other argument of the same call, read-only ones included. `f(&xs, xs)` is rejected (`E0301`); the mechanical fix is `let s = xs`, an O(1) snapshot.

**Memory management.** Unique ownership with hidden RC and copy-on-write. Values cannot form cycles, so RC cannot leak. Stack or heap exhaustion is a process-level fail-stop `abort`, not a `trap`, and is outside every "never traps" claim.

**Concurrency.** `par for` and `par { a; b }` only; results join in lexical order. Children take read-only values, disjoint `mut` parts, and only capability operations that std marks `stable` (the result is a function of the arguments for the block's duration: `ReadDir`, `ReadTable` snapshots). `Clock`, `Net`, `Rand` and all writes are rejected in children.

**Capabilities.** Authority is a parameter of capability type. Capabilities are second-class: they can be passed down or bound to a `let`, but never stored, returned by user functions, or captured (v0 has no closures). Std attenuators (`subdir(dir, p)`, `connect(net, host)`) return narrower capabilities to a local; the row charges them to the parent parameter.

**Interfaces.** Each function has a row (`! {dir: read, trap, div, declass: auth.verify}`). Rows are inferred for private functions and written as an upper bound on `pub` ones. Contracts are never inferred. The interface (types, row, contracts) is persisted with its own hash.

**Verification.** SMT over linear integers, uninterpreted functions and lengths, plus two additions:
- *Element refinements*, `List[u64 where it < nodes.len]`, instantiated at each index read (array-property fragment). This is how arena indices are proved.
- *A sound `%` lemma*: `b > 0 ==> 0 <= a % b < b`.

Loops take explicit `invariant` clauses; range bounds (`a <= i < b`) come free and nothing else is inferred in v0. Std has no global axioms: bounds are preconditions (`fill requires n <= MAXLEN`), and `len <= MAXLEN` is a `List` invariant established only by those constructors. The solver runs with a fixed seed and a step budget.

**Obligation status.** No assumed fact is ever merely tested.
- Bounds, overflow, call-site `requires` and struct invariants must be `proved`. Otherwise the code is rejected and the agent uses a trapping or `Result` operation.
- An `ensures` is `proved`, or written `checked ensures` and enforced at run time on exit (adds `trap` to the row; `old()` is a COW snapshot). Callers may assume it either way.
- `refuted(model)` and `unknown(budget)` are errors.
- `prop` blocks are `tested(n)` and are never assumed by anything.

**Struct invariants.** Passing `&r.f` suspends `r`'s `where` clause. It becomes an obligation where the call or `par` block ends, provable only from the callees' `ensures`.

**Secrets.** `opaque type auth.PwHash = Bytes` hides the representation outside module `auth`.
- *Outside the module* an opaque value can only be moved, passed or stored. It has no `==`, ordering, `to_str`, length or indexing; structs containing one derive none of these and cannot be `Map` keys.
- *Inside the module* the representation is secret-labelled and follows the constant-time discipline. It may flow only through `ct_*` primitives and arithmetic, never into a branch condition, index, loop bound, allocation size, trapping operation, `?`, or capability argument. Container lengths are public.
- `declass(e)` exists only inside the module and puts `declass: <fn>` in the row of every transitive caller.

Hence no secret-dependent control flow exists anywhere, and no pc label is needed.

| | Guarantee | Check | Trusted base |
|---|---|---|---|
| Memory safety | No use-after-free, double free, uninitialised read or out-of-bounds access. No `trap` in the row means no trap; resource exhaustion aborts. | Initialisation and move checking; exclusivity over all arguments; proved-only safety obligations. | Checker, VC generator, solver, RC/COW runtime, std containers. |
| Data-race freedom | No races; `par` results are schedule-independent. | Exclusivity on children; `stable`-only capability operations. | Checker, scheduler, std `stable` marks (external mutation of a directory is assumed absent). |
| Security | (a) A function reaches only what its capability parameters derive. (b) Outputs and program-level timing are independent of opaque values, except through the named `declass` functions. | (a) No globals, FFI only in std. (b) Type abstraction outside the module; constant-time typing inside. | Checker, std capabilities, each `declass` body. Hardware timing is out of scope. |

Departures from the research:
- Full information-flow typing has the highest annotation burden. Argot confines labels to opaque modules; elsewhere secrecy is ordinary type abstraction with zero annotations.
- Liquid-style invariant inference is deferred. It needs Horn solving and gives non-local failures.
- No proof certificates in v0, so the solver stays trusted.

## 3. Surface

```
def   := ['opaque'] 'type' Name '=' type ['where' pred]
       | ['pub'] 'fn' name '(' params ')' ['->' type] ['!' row] ['doc' str]
         {'requires' pred | ['checked'] 'ensures' pred | 'decreases' e} block
       | 'prop' name '(' params ')' ['requires' pred] block
param := ['mut'|'own'] name ':' type
stmt  := 'let' x '=' e | 'var' x '=' e | lv op e | 'if' | 'match' | 'return' e
       | 'for' x 'in' e {'invariant' pred} block
```

- ASCII only; keywords are single common tokens. Braces, newline-terminated; whitespace is never significant.
- `[T]` generics, so the grammar is LL(1) and prefix-checkable.
- Locals are never annotated. One call form, one loop, one conditional. Meaningful identifiers are kept.
- Dotted names (`auth.verify`) give a module hierarchy over a flat definition list.
- **Rust-isms are accepted on input** and normalised by `fmt` with a `W0001` note: `List<u64>`, `;`, `&mut r`, `r: &Ring`.
- `%` is ordinary; the fragment no longer forbids it.

Canonical form: one statement per line, single spaces, no indentation. The research's ~25% saving was measured on mainstream languages only, so the experiment includes an indented arm and the default follows the result. Hashes are over the canonical form.

## 4. Agent interface

Text is the source (Zero's graph-store churn was its cost), with hash guards and definition addressing.

**Full picture.**
- `argot sig` prints the module tree with counts and `doc` lines. `argot sig <module>` prints one line per definition: interface, row, and status counts (`proved 5, checked 1`).
- `argot ctx <def>` prints a definition plus the interfaces it mentions, which is exactly the checker's input.
- `argot who <def|cap|declass>` gives reverse edges.
- `argot caps` prints the capability derivation tree from `main`.
- `argot cost <def>` lists statements that can trigger an O(n) copy.

**Edits.** Statements are addressed by ordinal, `def#n`, never by text.
- `argot put <def>[#n-m] --base <hash>` replaces a definition or a statement range.
- If the interface would change, `put` is refused and returns the blast radius (the callers to recheck) unless `--iface` is given.
- Cache key: body hash, dependency interface hashes, and checker and solver versions. A definition is rechecked only when one of these changes.

**Diagnostics.** Line records with stable codes. Fixes are template-only: trapping or `Result` variant, snapshot, row entry, `checked`.

```
E0412 bounds.unproved at=ring.push#2 base=9f2c
 need: r.head + r.len < r.buf.len
 model: r.buf.len=4 r.head=3 r.len=2
 fix1 replace #2: `set_trap(&r.buf, r.head + r.len, x)` iface: +trap callers=3
 apply: argot fix E0412@ring.push#2 1
```

**Latency (warm).** Non-SMT checks under 50 ms per definition; SMT p95 under 300 ms, with a deterministic `unknown(budget)`.

**Bundled.** A core spec of at most 3k tokens (grammar, rules, code index), plus `argot doc <name>` for std and error codes on demand.

## 5. Examples

**E1: ring buffer**

```
type Ring = {buf: List[u64], head: u64, len: u64}
  where len <= buf.len && head < buf.len

fn new(cap: u64) -> Ring
  requires 0 < cap && cap <= MAXLEN
  ensures result.len == 0 && result.buf.len == cap
{ Ring{buf: fill(cap, 0), head: 0, len: 0} }

fn push(mut r: Ring, x: u64) -> Bool
  ensures result == (old(r.len) < r.buf.len)
  ensures r.len == old(r.len) + (if result {1} else {0})
  ensures r.buf.len == old(r.buf.len)
{
  if r.len == r.buf.len { return false }
  r.buf[(r.head + r.len) % r.buf.len] = x
  r.len += 1
  true
}

fn pop(mut r: Ring) -> Option[u64]
  ensures is_some(result) == (old(r.len) > 0)
  ensures r.len == old(r.len) - (if is_some(result) {1} else {0})
{
  if r.len == 0 { return None }
  let x = r.buf[r.head]
  r.head = (r.head + 1) % r.buf.len
  r.len -= 1
  Some(x)
}

prop fifo(xs: List[u64], cap: u64) requires 0 < cap && cap <= MAXLEN && xs.len <= cap {
  var r = new(cap)
  for x in xs { push(&r, x) }
  for x in xs { assert pop(&r) == Some(x) }
}
```

- **Proved:**
  - `fill`'s precondition, from `new`'s `requires`.
  - Both indices, by the `%` lemma with `buf.len > 0` from the invariant.
  - No overflow, from the `List` invariant `len <= MAXLEN = 2^48`.
  - Invariant preservation and every `ensures`.
- The row is `! {}`.
- **Tested only:** FIFO order, `tested(1000)`. Nothing assumes it.

**E2: parallel word count**

```
fn count_one(dir: ReadDir, name: Str) -> Result[Map[Str, u64], IoErr] {
  let text = read(dir, name)?
  var m = Map.new()
  for w in split_ws(text) { m[w] = add_trap(get(m, w, 0), 1) }
  Ok(m)
}

pub fn count_words(dir: ReadDir, names: List[Str]) -> Result[Map[Str, u64], IoErr] ! {dir: read, trap}
{
  let parts = par for n in names { count_one(dir, n) }
  var total = Map.new()
  for p in parts {
    for (w, c) in p? { total[w] = add_trap(get(total, w, 0), c) }
  }
  Ok(total)
}
```

- Proving the counts cannot overflow needs a sum invariant outside the fragment. Plain `+` is therefore rejected; the code uses `add_trap` and the row carries `trap`. The original example hid this.
- `read` on `ReadDir` is `stable`, so it is allowed in children. `parts` is in input order and the merge is sequential, so the result and the first error are schedule-independent.

**E3: handler**

```
opaque type auth.PwHash = Bytes

fn auth.verify(h: PwHash, token: Bytes) -> Bool ! {declass}
  doc "constant-time compare of h with hash(token)"
{ declass(ct_eq(h, hash(token))) }

type User = {id: u64, name: Str, pwhash: auth.PwHash}
type Req = {user_id: u64, token: Bytes}
type Resp = {status: u16, body: Str}

fn parse(raw: Bytes) -> Result[Req, ParseErr]
  ensures is_ok(result) ==> val(result).token.len <= 64
{ ... }

pub fn handle(raw: Bytes, db: ReadTable[u64, User]) -> Resp ! {db: read, declass: auth.verify}
{
  let req = match parse(raw) { Ok(r) => r, Err(_) => return Resp{status: 400, body: "bad request"} }
  let u = match get(db, req.user_id) { Some(u) => u, None => return Resp{status: 404, body: "not found"} }
  if !auth.verify(u.pwhash, req.token) { return Resp{status: 403, body: "forbidden"} }
  Resp{status: 200, body: concat("hello ", u.name)}
}
```

1. `hex(u.pwhash)`, `slice`, `.len`, `u == v` and `to_str(u)` do not typecheck outside `auth`. The byte-extraction attack needs a new `declass` function inside `auth`, and that function would appear by name in `handle`'s row.
2. `auth.verify` cannot branch on `h`, so a caller holding a `Clock` learns nothing by timing it.
3. Authority is exactly `{db: read}`. There is no `trap`, so untrusted bytes cannot crash `handle`.
4. `argot who declass` lists the declassifier bodies. That is the whole security review surface.

## 6. Prototype plan (about 6 days)

- A parser with Rust-ism normalisation, and a canonical printer.
- A checker: types, conventions, all-argument exclusivity, capability second-classness and `stable` classes, row inference, opaque abstraction, constant-time typing.
- A VC generator with `old`, explicit invariants, element-refinement instantiation and the `%` lemma, targeting Z3 with a fixed seed and step limit.
- An interpreter that copies eagerly (the reference semantics) and enforces `checked ensures`.
- A `prop` runner.
- The CLI: `check`, `sig`, `ctx`, `who`, `put` with blast radius, `fix` with template fixes, and a persisted interface store.
- The **soundness corpus**: S1–S10 from the review plus mutants, which must all be rejected.

Stubbed: RC/COW and real threads (memory and race safety of a native backend stay untested), code generation, user generics, the `caps` and `cost` views, most of std.

## 7. Weaknesses and falsification

- **Online guessing.** `verify` is still an oracle, and each `declass` body is trusted.
- **Indices.** Element refinements prove an index is in range, not that it is the *right* one. Shrinking an arena forces re-proof or trapping accesses.
- **No closures or generics** in v0, so `for` replaces `map` and costs tokens.
- **No shared-state concurrency.** `stable` trusts that directories are not mutated externally.
- **Explicit invariants** cost tokens and loops. Compositional proofs remain weak (DafnyComp about 7%).
- **`checked ensures`** converts proof failure into run-time traps.
- **Contract tokens.** E1 is roughly 35% larger than unverified Rust (reviewer's hand estimate).
- **Copy-on-write cliffs**, a trusted solver, and no pretraining data.

**Experiment.** About 30 tasks: value-shaped, graph- or shared-state-shaped, and security-seeded. Arms: Argot flat, Argot indented, Rust, Rust restricted to value style, Verus, typed Python. The same agent runs every arm with the best available tooling. Measure repair loops, session tokens, pass rate, and seeded violations caught statically.

The bet is false if any of these hold:
- The checker accepts any corpus program, or an agent run produces an accepted violation.
- Argot does not beat Verus on loops and tokens, or costs more than 1.3x plain Rust on value-shaped tasks.
- Argot loses by more than 1.5x on graph or shared-state tasks.
- More than 40% of `ensures` end `checked`, or more than 40% of index accesses are trapping.
- Repairs oscillate on exclusivity, invariant or fragment errors at Rust-like rates.

## 8. Changes from review

**Fixed:**
- **S1:** the global length axiom is gone; bounds are std preconditions. `new` now requires `cap <= MAXLEN`.
- **S2, S4, S5:** the `secret` field label is replaced by opaque types. There are no operations outside the module and no secret control flow inside it. `declass` rows name the declassifier.
- **S3:** the constant-time rule makes program-level timing independent of secrets.
- **S6:** exclusivity covers read-versus-`mut` overlap, with explicit snapshots.
- **S7:** struct invariants are suspended on a `mut` projection and re-proved where it ends.
- **S8:** `stable` capability classes for `par`.
- **S9:** exhaustion is defined as `abort`, outside the trap claim.
- **S10:** E2 now carries `trap`.
- **Structural:** loop invariants, element refinements, scoped attenuation through capability locals, persisted interfaces with blast radius, and corrected cache keys.
- **Surface and interface:** Rust-ism normalisation, `%`, statement ordinals, `doc`, hierarchical `sig`, `caps`, `cost`, template-only fixes (the `because:` line is dropped), and `argot doc`.
- **Prototype and experiment:** closures dropped instead of claimed, the shuffle test removed, six days instead of four, Verus, value-style Rust and indented arms added, and soundness added as a falsification criterion.

**Rejected or altered:**
- **`proved-assuming` taint.** Replaced by something stronger: unproved contracts are enforced at run time, so nothing is ever assumed on test evidence.
- **Nominal `Idx[A]`.** Element refinements give the same bounds proofs without branding machinery, and show the target arena in the type.
- **Forbidding `Clock`/`Net` near secrets.** Unnecessary under abstraction plus constant-time typing, and it would forbid ordinary handlers.
- **`&x` misleads.** Kept: Swift and Hylo use it for in-out, and `&mut x` is accepted and normalised.
- **Liquid-style invariant inference.** Deferred, for locality and determinism.
- **Flat canonical form.** Kept as the default hypothesis, now tested by an arm.