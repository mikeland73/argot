# Argot design candidate: proof-carrying contracts, maximum assurance (revised)

Grounding: `docs/research.md` (cited as R§n). Nothing here has been built or run; all figures are targets.

## 1. Thesis and bet

An LLM author is an untrusted producer, so every definition ships a replayable acceptance record that clients check instead of re-proving (R§1 Truss; R§3 proof-carrying code). The contract is the dependency unit (R§2 implications 5-6).

The review showed the original overreached: functional specifications over sequence models are not in a certificate-checkable fragment. The revision splits a contract in two:
- **`ensures` / `inv`**: linear-integer safety facts, proved automatically with no hints.
- **`law`**: executable properties, property-tested, never assumed by any proof.

**The bet:** a hint-free, decidable safety fragment plus tested laws catches more seeded bugs than Rust with tests, at no more than 1.3x session tokens, because the agent never writes a proof step and every verdict is deterministic.

**Departure from R§2 implication 5:** I keep SMT but confine it to quantifier-free linear arithmetic, giving up full functional proofs. Reason: R§1 (F* flakiness), VERINA's 3.6% proof rate, and DafnyComp's 7% all price the hint regime as expensive. Liquid-style fragments are the cheap end (R§3).

## 2. Core semantics

**Data model.** Mutable value semantics (Hylo, R§3): no references, no lifetimes. Parameter conventions are default (immutable), `mut` and `own`. Every type has a kind: `share` (immutable, copyable), affine (default) or `lin` (must be consumed). A struct's kind is the most restrictive of its fields.

**Memory.**
- *What:* no use-after-free, double free, uninitialised read, null, out-of-bounds access or unchecked overflow. `lin` values are consumed on every normal and error return. A trap (OOM, stack, failed `check`) aborts the task tree, and that guarantee does not survive it.
- *How:* a per-function ownership pass with these rules:
  - `Shared[T]` requires `T: share`.
  - `?` with a live `lin` value is rejected (`LIN004`); consume it first.
  - Two `mut` arguments must be disjoint paths. Distinct variables or fields are disjoint; `mut a[i], mut a[j]` emits the obligation `i != j`.
  - `a[i]` and `x + y` emit obligations. `checked_add` returns `Option`; `sat_add` and `get` emit none and are counted by `argot query fallbacks`.
- *Trusted:* checker, allocator, `Array`/`Map` primitives.

**Concurrency.** Structured fork-join only: `par for` and `par { a; b }`.
- *What:* no data races, no deadlock, results ordered by input index.
- *How:* a `par for` body may capture only `share` values plus its own element. In `par { a; b }` each affine, `lin` or `mut` path is captured by at most one branch.
- *Trusted:* checker, scheduler.

**Authority.** No ambient authority; I/O needs a capability argument. `cap type`, `secret type`, `declassify` and `extern` are legal only in `trusted` definitions. The store accepts those only with a signature from a human review key, and the checker rejects the keywords elsewhere. Any `impl` of a contract that declares a `cap` or `secret` type must itself be trusted. Values of those types cannot be built by literal outside their declaring module.

**Information flow.** A `secret type` is nominal and opaque. Untrusted code can move, store and pass it, and nothing else: no lifting, no equality, no use as an index, bound, map key or branch condition. Every operation on it is a function of its trusted module. Inside a trusted module, a non-`declassify` function with secret inputs must return only secret kinds, be proved trap-free and loop only on public bounds.
- *What:* untrusted code is noninterferent in secrets, modulo the enumerated declassifiers. Each declassifier receives only provider-minted secrets, because none can be forged or derived. Timing is not covered.
- *Residual:* public arguments to a declassifier are attacker-chosen, so `verify` permits online guessing. That is the reviewed meaning of the declassifier, not a checker property.
- *Trusted:* checker, the signed namespace (`argot query trusted` is the review surface, R§4.1).

**Termination.** `for` iterates finite collections. `while` and recursion need `decreases` (a linear obligation); otherwise the function carries `diverges`, which propagates to callers. "Total" means no `diverges` and no unproved trap obligation, modulo resource exhaustion.

**Verification layer.** Obligations: bounds, overflow, disjointness, `decreases`, `requires` at calls, `ensures`, invariant preservation, and **refinement** (impl `inv` implies contract `inv` under the impl's ghost definitions).
- *Fragment:* linear integer arithmetic over variables, fields, `len` and integer ghost functions (uninterpreted to clients). `*` by literals only. `%` and `/` are atoms with bound axioms. This rule is syntactic, so the agent can predict membership.
- *No proof syntax.* An unprovable fact is established by `check e` (a runtime trap, then a known fact) or moved to a `law`. Functions with unproved traps are labelled `traps` in the skeleton.
- *Acceptance:* Z3 at a pinned version, seed and resource limit; verdicts are cached by hash(VC, solver configuration) and shipped. Where a per-path Farkas certificate exists, a solver-free checker replays it and the label is upgraded.
- *Labels:* each obligation is `cert` or `smt`; each law is `tested(seed, cases)`. Laws are never hypotheses.

**Total trusted base:** parser, checker, VC generator, pinned Z3 (for `smt` verdicts), certificate checker, runtime, signed namespace, three arithmetic axioms.

## 3. Surface

Rust/Dafny-shaped (R§2 rows 2-3).

```
unit     := ["trusted"] (contract | impl) | fn
contract := "contract" Name "{" (typedecl | ghostsig | inv | fnsig | law)* "}"
impl     := "impl" Name ":" Name "{" (typedef | ghostdef | inv | fndef)* "}"
typedecl := ["cap" | "secret"] "type" Name [":" kind] ["=" type]
fnsig    := ["declassify"] "fn" name "(" params ")" ["->" type] ["diverges"] spec*
spec     := ("requires" | "ensures") expr
law      := "law" name "(" params ")" spec* block
param    := ["mut" | "own"] name ":" type
stmt     := "let" | "var" | assign | "if" | "match" | "for" | "while" inv* [decreases] | "par" | "check" expr | "return" | expr
```

- ASCII, full common words, no new glyphs.
- Impl functions repeat parameter types, so a body is editable without loading its contract.
- Canonical form: one statement per line, single spaces, zero indentation (examples are indented for this document only). Expected saving: 10-25%.
- Bundled spec target: under 6k tokens. There is no lemma catalogue.

**Honest token cost.** Contracts plus laws replace unit tests; they do not sit on top of them. Target: within 1.3x of Rust with equivalent tests. Unmeasured.

## 4. Agent interface

**Queries.** All return canonical code plus line records.
- `closure <def>`: the definition and the contracts it uses. Sufficient for the checker, not always for the agent.
- `explain <def>`: adds impl invariants, ghost definitions and the facts known at each obligation.
- `callers <def>`, `uses <ensures>`: reverse edges.
- `authority <fn>`: capabilities transitively reachable.
- `flows <secret type>`: every function that holds it, and the reachable declassifiers.
- `skeleton`, `fallbacks`, `trusted`.

Content addressing is used only for cache keys and stale-patch rejection; I claim no accuracy benefit (R§2: none measured).

**Edits.** `argot patch <def-id> --base <hash>`; no text diffs. Contract edits are a separate patch class and need `--contract`. Fixes never propose weakening a contract.

**Diagnostics.** Stable codes, interpreter-confirmed counterexamples, and fixes offered only when already verified.

```
E VC014 overflow-unproved
def RingArr.push @d:7f3a obligation 2/7
goal r.head + r.len <= 18446744073709551615
known r.head < len(r.buf); r.len < len(r.buf)
cex len(r.buf)=18446744073709551615 r.head=18446744073709551614 r.len=2
cause impl inv gives no upper bound on len(r.buf)
fix 1 impl-local verified: add to inv `len(r.buf) <= 1 << 32`
```

**Latency targets.** Check plus replay under 50 ms per definition. Proving is bounded by the solver resource limit, not wall clock.

## 5. Examples

**E1: ring buffer**
```
contract Ring {
  type Ring
  ghost fn cap(r: Ring) -> int
  ghost fn count(r: Ring) -> int
  inv(r: Ring) 0 < cap(r) && cap(r) <= 1 << 32 && 0 <= count(r) && count(r) <= cap(r)
  fn new(n: u64) -> Ring
    requires 0 < n && n <= 1 << 32
    ensures cap(result) == n && count(result) == 0
  fn push(mut r: Ring, x: u64) -> bool
    ensures cap(r) == old(cap(r))
    ensures result == (old(count(r)) < cap(r))
    ensures count(r) == old(count(r)) + if result { 1 } else { 0 }
  fn pop(mut r: Ring) -> Option[u64]
    ensures cap(r) == old(cap(r))
    ensures result.is_some() == (old(count(r)) > 0)
    ensures count(r) == old(count(r)) - if result.is_some() { 1 } else { 0 }
  law fifo(n: u64, k: u64, xs: Array[u64])
    requires 0 < n && n <= 64 && len(xs) <= n
  {
    var r = new(n)
    for i in 0..k { check push(r, i) && pop(r) == Some(i) }
    for x in xs { check push(r, x) }
    for x in xs { check pop(r) == Some(x) }
    check pop(r) == None
  }
}
impl RingArr : Ring {
  type Ring = {buf: Array[u64], head: u64, len: u64}
  inv(r: Ring) len(r.buf) <= 1 << 32 && r.head < len(r.buf) && r.len <= len(r.buf)
  ghost fn cap(r: Ring) -> int = len(r.buf)
  ghost fn count(r: Ring) -> int = r.len
  fn new(n: u64) -> Ring { Ring{buf: Array.fill(n, 0), head: 0, len: 0} }
  fn push(mut r: Ring, x: u64) -> bool {
    if r.len == len(r.buf) { return false }
    r.buf[(r.head + r.len) % len(r.buf)] = x
    r.len = r.len + 1
    true
  }
  fn pop(mut r: Ring) -> Option[u64] {
    if r.len == 0 { return None }
    let x = r.buf[r.head]
    r.head = (r.head + 1) % len(r.buf)
    r.len = r.len - 1
    Some(x)
  }
}
```
Proved, all linear and hint-free: refinement of the contract invariant, every index in bounds, no overflow or underflow, the capacity and count equations. Tested only: FIFO order, including wraparound through the `k` pre-rotation. A client may rely on `count` arithmetic in its own proofs but not on element order.

**E2: parallel word count**
```
fn count_one(p: Path, fs: ReadDir) -> Result[Map[Str, u64], IoErr] {
  let text = fs.read(p)?
  var m = Map.new()
  for w in text.split_ws() { m[w] = m.get(w, 0).sat_add(1) }
  Ok(m)
}
fn count_words(files: Array[Path], fs: ReadDir) -> Result[Map[Str, u64], IoErr] {
  let parts = par for p in files { count_one(p, fs) }
  var total = Map.new()
  for part in parts {
    for (w, n) in part? { total[w] = total.get(w, 0).sat_add(n) }
  }
  Ok(total)
}
```
`ReadDir` is a trusted `cap type` of kind `share`, attenuated from a linear `Dir`. The `par for` body captures only `fs` and its own `p`. Checked without annotations: the only authority is reading under that directory, there are no races, merge order is fixed, and both functions terminate. Saturation is deliberate and shows up in `query fallbacks`. Not proved: that the counts are correct. That would be a law over a mock directory.

**E3: handler**
```
trusted contract Users {
  cap type Db : share
  secret type PwHash
  type User = {id: u64, name: Str, pw_hash: PwHash}
  fn find(db: Db, name: Str) -> Option[User]
  declassify fn verify(h: PwHash, pw: Bytes) -> bool
}
contract Http {
  type Request = {name: Str, password: Bytes}
  type Response = {status: u16, body: Bytes}
  fn parse(raw: Bytes) -> Result[Request, ParseErr]
    ensures match result { Ok(q) => len(q.name) <= 64, Err(_) => true }
}
fn handle(raw: Bytes, db: Users.Db) -> Http.Response {
  let req = match Http.parse(raw) { Ok(q) => q, Err(_) => return Http.Response{status: 400, body: b""} }
  let u = match Users.find(db, req.name) { Some(u) => u, None => return Http.Response{status: 404, body: b""} }
  if !Users.verify(u.pw_hash, req.password) { return Http.Response{status: 403, body: b""} }
  Http.Response{status: 200, body: render(u.id, u.name)}
}
```
Checked facts:
- `handle` holds only `db`, and no untrusted code can construct a `Db`.
- `body: u.pw_hash` fails with `IFC001`. So does any slicing, hashing or comparing of a `PwHash`, which removes the reviewer's laundering loop: `verify` can only ever see a hash that `find` produced.
- An agent-written `declassify fn dump` is rejected with `TRU001` (not in the signed namespace).
- `parse` carries no `diverges` and no `traps` label, so it returns on every input.

Not checked: that the signed `verify` implementation compares correctly, or that guesses are rate-limited.

## 6. Prototype plan

**Week one (5 days), Python.**
1. Parser, canonical printer, file-per-definition store keyed by hash.
2. Kind/ownership checker, including the `par`, `?`, disjointness, trusted-namespace and opaque-secret rules. Signatures are stubbed as a path allowlist.
3. Tree-walking interpreter with mock `Dir` and `Db`, plus a seeded property runner for laws.
4. VC generator for the obligations in section 2; pinned Z3; verdict cache.
5. Diagnostics with interpreter-confirmed counterexamples; queries `closure`, `explain`, `callers`, `authority`.

**Stretch (week two).** The Farkas certificate path: per-path conjunctive VCs, multipliers obtained from Z3 as a satisfiable query, and a checker of about 200 lines with exact integers. Report the fraction of obligations that reach `cert`.

**Stubbed.** Native compilation, real parallelism (shuffled sequential order), fix synthesis beyond two templates, `flows`.

## 7. Weaknesses and falsification

- **Functional correctness is tested, not proved.** This is a real retreat from "maximum assurance".
- **Z3 stays in the trusted base** for every `smt`-labelled verdict.
- **The signed namespace is a human bottleneck** and a single point of failure for flow claims.
- **Opaque secrets are rigid.** Every new operation on a secret needs a trusted edit.
- **The VC generator is trusted.** Mitigation: differential mutation tests against the interpreter.
- **`check` and saturating operations can hide weak reasoning.** They are counted, not prevented.
- **Composition is relocated, not solved.** Only linear facts compose by proof.
- **Zero pretraining data** (R§4.4), and timing channels are ignored.

**Falsifying experiment** (thresholds fixed before the run). About 30 tasks: the E1-E3 families plus 3-5-deep contract chains. Three arms: Argot, Argot `--no-vc` (kinds, capabilities and laws only), and Rust where the agent also writes tests (R§4.2 null). Metrics: success, repair loops, session tokens, seeded-bug escapes, fallback rate, and verdict flips over 5 reruns on two machines.

The bet is false if any of these holds:
- Argot exceeds 1.3x the Rust arm's session tokens without catching seeded bugs that arm misses;
- Argot does not beat `--no-vc` on seeded-bug escapes (then the VC layer is not paying);
- agents resolve more than 25% of safety obligations by `check` or saturating fallbacks.

Separately, if no verdict flips are observed and `cert` coverage is under half, the certificate path is dropped and this candidate collapses into the survey's bundle A with capabilities.

## 8. Changes from review

**Accepted**
- S1: secrets are nominal and opaque; lifting is removed; declassifier inputs are unforgeable by construction.
- S2: `cap`, `secret`, `declassify` and `extern` are confined to a signed namespace enforced by the checker and the store.
- S3: `Shared[T: share]`.
- S4: the leak claim is limited to normal and error returns; `?` with live `lin` is rejected; no partial operations or loop bounds on secrets.
- S5: the sequence model, admitted sequence lemmas and `by` hints are removed; FIFO becomes a law; invariant refinement is a stated obligation; the E1 impl invariant is fixed.
- S6: disjointness obligation for `mut` projections; `par for` capture rule; `decreases` and `diverges`.
- Ergonomics: impl parameter types reinstated; T2 deleted; contract-weakening fixes removed; smaller spec.
- Prototype: pinned Z3 with a verdict cache is the default acceptor; certificates are a gated stretch; variance is replaced by seeded-bug escapes and a `--no-vc` ablation; the baseline is Rust with tests.
- Full picture: `explain`, `callers`, `uses`, `authority`, `flows`; reduced claims for content addressing and skeletons.

**Rejected or partly rejected**
- *Drop certificates entirely.* Kept as a gated stretch. For per-path linear VCs the checker is small, and it is the only route to removing Z3 from the trusted base (R§3). The experiment can kill it.
- *Ghost functions are expert idiom.* Kept, but restricted to integer-valued functions. Some abstraction is needed to state a contract over a hidden representation; the dual-invariant cost is one refinement obligation.
- *Ban saturating and defaulting operations.* Kept and counted. Banning them would push every counter into `check` traps.
- *"One bit per `verify` is not a security property."* Agreed for forged inputs, which are now impossible. Online guessing with genuine hashes is inherent to password verification and is listed as residual, not fixed.