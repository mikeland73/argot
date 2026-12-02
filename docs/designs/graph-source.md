# Argot / Graph-as-Source: design document (revision 2)

## 1. Thesis and bet

A Argot program is a content-addressed graph of small definitions, each stored with checker-derived facts; there are no files. Agents read budgeted views and write name-addressed, hash-guarded patches, with bodies in mainstream Rust/Swift-shaped syntax (research implication 1). The "full picture" is the declared interface surface plus the consequences the checker reports for every change.

**The bet:** a fact-carrying graph behind a query/patch protocol lowers context tokens per edit and repair-loop count (research 4.3) compared with the same language, checker and fact queries over text files.

Research gives this no measured support: content-addressing is "speculative", repo maps give small end-to-end gains, and edit format matters less for frontier models. The expected effect is small, so the bet is tested cheaply before Argot's semantics are built (sections 6 and 7).

## 2. Core semantics

**Data model.** Structs, enums, `Array`, `List`, `Map`, `Option`, `Result`, with mutable value semantics (Hylo): no references. Parameters are `let` (default), `inout` or `sink`. Each definition has a *body hash* and an *interface hash*; the interface hash covers only what the agent declared (types including labels, `uses`, contracts). Names are metadata.

**Function values.** `Fn(A) -> B uses C` is a type. A bare `Fn` is pure. Closures and capabilities are second-class (Effekt): they may be passed down and called, never stored in data, returned or put in a `Table`. A closure's type lists the capability operations it captures.

**Memory.**
- *Guaranteed:* no use-after-free, double free, uninitialised read or out-of-bounds access. No leaks: data has no references and capabilities cannot be stored, so no cycle can be built.
- *Checked by:* a per-definition check of definite initialisation, `sink` moves and exclusivity. Bounds, overflow and division trap (defined) unless proven.
- *Runtime:* reference counting with in-place reuse (Perceus).
- *Trusted:* checker, runtime, collections.

**`notrap`** means exactly: no bounds, overflow, division or unwrap trap. It does not cover memory or stack exhaustion or non-termination. Those end the task with a defined `Exhausted` failure under a per-task fuel and memory budget.

**Concurrency.** Structured fork-join only: `par x in xs { ... }`.
- *Guaranteed:* no data races. Results are independent of schedule, assuming the outside world does not change during the `par`.
- *Checked by:* bodies capture only `let` data and `share` capabilities. Only read-only views are `share` (`DirR`, `TableR`); `Dir`, `Table`, `Net` and `Clock` are not. No branch can therefore write or observe time. Output is in input order, and the lowest-index trap or error wins.
- *Trusted:* checker, scheduler. Actors and channels are out of scope for v1.

**Authority.** Object capabilities, with no ambient authority, globals or FFI outside the prelude.
- Every `export` declares `uses`, an upper bound on capability operations. A body that exceeds it is rejected, so authority creep is an error, not a recorded fact.
- Private definitions are inferred, within their namespace only.
- A function-typed parameter contributes its own `uses` to the caller's bound.

**Information flow.** `secret` is a type-level label named by its field: `secret[User.pwhash] T`.
- A labelled value may only be stored in, passed to or returned as a type carrying that label. This includes capability operations, which take public types unless the prelude says otherwise. `Table[K,V].put` takes `V`, so labelled fields stay labelled in storage.
- Under a branch on a secret, these are rejected: assignment to public locations, capability operations, public returns and loops.
- Any trapping operation whose operands or control depend on a secret must be *proven* non-trapping, or the patch is rejected.
- User functions are monomorphic in labels. Only total prelude operations (`hash`, `==`, `hex`) are label-polymorphic.
- Declassification needs `Declass[L, T]`, scoped to one label and one result type. Login is `d.reveal(hash(pw) == u.pwhash)` with `d: Declass[User.pwhash, bool]`.
- A `policy` restricts who may hold a `Declass`.
- *Guaranteed:* noninterference from each label to everything unlabelled, up to listed `Declass` holders. Timing and `Exhausted` are excluded.
- *Trusted:* checker, prelude signatures.

**Verification.** Liquid-style `requires`, `ensures` and `invariant` in quantifier-free linear integer arithmetic with uninterpreted functions (implication 5).
- Obligations are local to one definition and go to a pinned solver with a fixed seed and resource-unit limits.
- Results are cached under (body hash, dependency interface hashes, solver version).
- Status is `proven`, `tested` (property-tested `prop`) or `open`, and is never conflated. Only secret-dependent trap obligations are hard requirements.
- *Trusted:* hasher, checker, VC generator, solver (until certificates), interpreter.

## 3. Surface

**Wire format.** Line-oriented; the first word is the record kind; code follows raw (no JSON). A code record ends when its braces balance, and other records are one line. Blank lines and any indentation are accepted everywhere. A patch ends at `commit`.

```
q index budget 1500
q specs ns:ring
q slice api.handle depth 2 budget 4000
q facts holders:Declass[User.pwhash,_]
q grep "pwhash" ns:api
q log ring.push
dryrun retype db.get_user ...
```

A definition card:

```
def ring.push @7kq2
export fn push(r: inout Ring, x: u64) -> bool notrap
ensures result == (old(r.len) < r.buf.len)
facts notrap proven; callers 14
```

**Grammar sketch.**

```
def   := "export"? "fn" name "(" params ")" "->" type uses? "notrap"? contract* block
       | "type" name "{" fields "}" | "policy" name ":" rule | "prop" name block
uses  := "uses" capop ("," capop)*
type  := name | name "[" types "]" | "secret" ("[" label "]")? type | "Fn(" types ")" "->" type uses?
param := name ":" ("inout"|"sink")? type
```

**Lexical choices.**
- ASCII, word operators, common single-token keywords, full identifiers.
- No semicolons.
- The canonical view is indented by two spaces. The ~25% saving from dropping formatting is input-only and summary-grade, and agents emit indentation anyway.
- Guards are 4 base32 characters. Agents address by name.

**Canonical form.** The parser is lenient and the printer is canonical. `export ns` and `import` give a lossless text round trip, so grep, diff and git still work.

## 4. Agent interface

**Full picture by scale.** Every query takes a `budget`; truncation is explicit.

| Scale | What the agent gets |
|---|---|
| 1k definitions | `q index` lists each namespace with its export signatures (a few thousand tokens). `q specs` adds contracts, `uses` and policies. All signatures are available but are not the default, because look-alike cards are the context-rot case. |
| 100k | `q index` is recursive. Work happens in `q slice X depth 2`: target body, direct dependency bodies, transitive interfaces. Context per edit is bounded by the slice. |
| 10M | Nobody reads it all. The global picture is the declared surface (`q specs`), global fact queries (`holders:`, `uses:Net.send`) and consequences from `dryrun`. |

Namespace cards hold export signatures, not counts and not generated prose (generated context files reduce success).

**Patch model.** Atomic, multi-definition, guarded per definition.

```
patch
set ring.push @7kq2
export fn push(r: inout Ring, x: u64) -> bool notrap
...
}
rename ring.len ring.size
commit
```

- The server records each patch's read set: the interface hashes of every dependency it was checked against. Commit is rejected if a guard is stale or any read-set hash changed, which closes write skew.
- Disjoint patches still commute.
- Semantic operations (`rename`, `move`, `addparam`, `retype`) run on the server.
- Every commit and `dryrun` returns a fact delta:

```
ok c:412
delta interface api.notify changed: uses +Net.send
delta dependents 312 rechecked; 3 exceed declared uses (listed); proofs invalidated 2
```

**Diagnostic example** (the reviewer's laundering attack):

```
diag F210 label-mismatch def api.touch
at stmt 2 expr hex(u.pwhash)
why secret[User.pwhash] Str stored in public field User.name
path User.pwhash -> hex -> User.name
fix none; needs Declass[User.pwhash, Str]; policy api.noleak forbids holders in ns api
```

Staged fixes exist only for mechanical repairs (rename, missing match arm, widen `uses`). The checker never synthesises code, because low-quality fixes cause oscillation.

**Latency target.**
- A body-only patch is checked against dependency interfaces plus private inference within its namespace: under 50 ms p95, independent of graph size.
- A body edit cannot change an interface hash, so it never cascades.
- An interface change costs time proportional to its dependents, and `dryrun` reports that count first.
- Refinements: under 300 ms per definition, cached.

## 5. Examples

**E1: ring buffer.**

```
type Ring { buf: Array[u64], head: usize, len: usize }
invariant Ring r { r.buf.len > 0 and r.len <= r.buf.len and r.head < r.buf.len }

export fn new(cap: usize) -> Ring notrap
requires cap > 0
ensures result.len == 0 and result.buf.len == cap
{
  return Ring { buf: Array.fill(cap, 0), head: 0, len: 0 }
}

export fn push(r: inout Ring, x: u64) -> bool notrap
ensures result == (old(r.len) < r.buf.len)
ensures result ==> r.len == old(r.len) + 1
{
  if r.len == r.buf.len { return false }
  let room = r.buf.len - r.head
  let i = if r.len < room { r.head + r.len } else { r.len - room }
  r.buf[i] = x
  r.len = r.len + 1
  return true
}

export fn pop(r: inout Ring) -> Option[u64] notrap
ensures result.is_some == (old(r.len) > 0)
ensures result.is_some ==> r.len == old(r.len) - 1
{
  if r.len == 0 { return None }
  let x = r.buf[r.head]
  r.head = if r.head + 1 == r.buf.len { 0 } else { r.head + 1 }
  r.len = r.len - 1
  return Some(x)
}

prop fifo { ... push sequence then pop sequence yields same order ... }
```

- *Proven:* invariant preservation, bounds, no overflow, length contracts.
- *Not proven:* FIFO order (`tested`); allocation of `cap` words (may end in `Exhausted`).
- *Cost:* the reviewer estimates about 380 tokens against 220 for unverified Rust. Contracts, not syntax, are the cost, and they are the price of goal 2.

**E2: parallel word count.**

```
fn count_file(dir: DirR, name: Str) -> Result[Map[Str, u64], IoErr]
{
  let text = dir.read(name)?
  var m = Map.new()
  for w in text.split_ws() {
    m[w] = m.get(w, 0) + 1
  }
  return Ok(m)
}

export fn count_all(dir: DirR, names: List[Str]) -> Result[Map[Str, u64], IoErr] uses DirR.read
{
  let parts = par name in names { count_file(dir, name) }
  var total = Map.new()
  for p in parts {
    for (w, n) in p? {
      total[w] = total.get(w, 0) + n
    }
  }
  return Ok(total)
}
```

`DirR` is `share`; a caller holding `Dir` passes `dir.readonly()`. Replacing the body with `dir.write(...)` or `clock.now()` fails with `F120 capture-not-share`. The first `Err` in input order is returned.

**E3: handler.**

```
type User { id: u64, name: Str, pwhash: secret Bytes }
type Req { path: Str, query: Map[Str, Str] }
type Resp { status: u16, body: Str }
policy noleak: no holder Declass[User.pwhash, _] in ns api

fn parse(raw: Bytes) -> Result[Req, ParseErr] notrap
{ ... }

export fn handle(raw: Bytes, users: TableR[u64, User]) -> Resp uses TableR.get
{
  let req = match parse(raw) {
    Ok(r) => r
    Err(e) => return Resp { status: 400, body: "bad request" }
  }
  let id = match req.query.get("id").and_then(u64.parse) {
    Some(n) => n
    None => return Resp { status: 400, body: "bad id" }
  }
  match users.get(id) {
    Some(u) => return Resp { status: 200, body: json.obj([("id", u.id.str()), ("name", u.name)]) }
    None => return Resp { status: 404, body: "not found" }
  }
}
```

```
def api.handle @k3vd
facts uses TableR.get (declared, exact); labels in result none; policy noleak holds; parse notrap tested
```

- `Resp.body` is public `Str`, so no `secret[User.pwhash]` value can reach it without a `Declass` that `noleak` forbids in `api`.
- `u.name` is public wherever it was written: the laundering `put` is F210 at the writer, and `handle` holds only `TableR`.
- `u64.parse` is a pure `Fn(Str) -> Option[u64]`, so it adds no authority.
- No `Net` or `Dir` is in `uses`.
- `parse` is `notrap` *tested* in the prototype (its loops need invariants). The claim is "no trap found", not "cannot crash".

## 6. Prototype plan

**Phase 0 (2 days): the bet alone.** `q` and `patch` over an existing Rust codebase with real names, using tree-sitter and `cargo check`. This runs arms (a), (b′) and (c) from section 7 with no Argot semantics. If (a) does not beat (b′), the graph store is dropped and Argot continues as text files with fact queries.

**Phase 1 (about 2 weeks): Argot core.** One TypeScript process.

1. **Store:** parser, canonical printer, both hashes, read-set validation, export/import.
2. **Checker:** types with labels, `uses` bounds, second-class closures and capabilities, initialisation/`sink`/exclusivity, `par` capture rule, implicit-flow rules.
3. **Interpreter:** tree-walking. `par` runs in forward, reverse and shuffled order and the results are compared, so a determinism bug is observable.
4. **Protocol:** `q`, `patch`, `dryrun`, fact deltas, diagnostics. Bundled spec: a 2k-token core plus `q help CODE` on demand, 6–8k in total.
5. **Verification:** off the critical path. Z3 for straight-line and `if` code (E1); everything else is `prop`.

**Stubbed:** RC and reuse, real threads, certificates, loop-invariant inference, user generics, label polymorphism, constrained decoding. A synthetic graph is used only to measure latency.

## 7. Weaknesses and falsification

- **No pretraining on the protocol.** A 6–8k spec is a standing context cost, and churn is costly (Zero).
- **Chattiness.** Many queries can raise session tokens (the +67% finding). Whole-definition `set` costs output tokens.
- **Monomorphic labels** force duplicate helpers for secret and public data until label generics exist.
- **Secret-dependent loops are banned**, which is restrictive for cryptographic code. Timing channels are uncovered.
- **Declared `uses` on exports** are extra tokens and a source of repair loops when bounds must widen.
- **Refinements cannot state functional correctness** (FIFO), and loops rarely reach `proven` in the prototype.
- **Second-class closures and capabilities** exclude callbacks stored in data. `par`-only concurrency excludes servers with shared evolving state.
- **The solver is in the trusted base.** `Exhausted` remains an availability channel.

**Falsifying experiment.** Tasks: E1 to E3 from scratch, plus 20 refactor and bug-fix tasks on a real-named codebase, with 5 runs per task per arm.

- (a) graph protocol
- (b) text files with ordinary tools
- (b′) text files plus the same read-only `q` commands and fact deltas
- (c) Rust with cargo

Measures: solve rate, session tokens, repair loops, stale-edit rejections.

- The graph bet is falsified if (a) does not beat (b′) by at least 20% in session tokens at equal or better solve rate, with run-to-run intervals not overlapping.
- If (b′) beats (b), fact access is the lever and the store is not.
- If no Argot arm matches (c), the approach loses to the null hypothesis (research 4.2).

## 8. Changes from review

**Accepted**
- **A1:** `secret` is now a type-level label. Capability operations and stored state are sinks. `flows` facts are gone, because flow is carried by types.
- **A2:** secret-dependent trapping operations must be proven. Secret-guarded loops are banned.
- **A3:** function types carry `uses`. Closures and capabilities are second-class.
- **A4:** only read-only views are `share`. E2 takes `DirR`. The prototype permutes `par` order.
- **A5:** `Declass[L, T]` is scoped. Policies restrict its holders.
- **A6:** `notrap` is defined narrowly. `Exhausted` is a defined failure. E3's parser claim is downgraded to `tested`.
- **A7:** capabilities cannot be stored, so there are no cycles. Commits validate the read set.
- **Incrementality:** the interface hash covers declared facts only. `uses` is a checked bound on exports. The latency claim is restricted to body-only patches.
- **Ergonomics:** brace-balanced framing, indented default view, no synthesised fixes, realistic spec size, `q grep`, `q log`, export/import, fact deltas, `dryrun`, signature-based cards.
- **Experiment:** arm (b′), a protocol-first Phase 0, repeated runs, real names, a two-week estimate.

**Rejected**
- **"Any definition under a policy must be `notrap`."** A trap leaks only if it depends on a secret. The narrower rule is sufficient and avoids forcing proofs on every handler.
- **Abandoning graph-as-source for files.** That is the hypothesis under test. Text export removes the tooling loss, and Phase 0 can end the bet in two days.
- **Replacing whole-definition `set` with sub-definition edits.** Edit failures come from exact text reproduction, which `set` avoids, and format is not a frontier bottleneck.
- **Covering timing and termination.** Constant-time checking is out of scope for v1 and is listed as a weakness.
