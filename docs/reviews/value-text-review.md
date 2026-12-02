# Adversarial review: candidate A ("value-text")

## 1. Soundness: programs accepted that break the claims

Nothing was executed; "accepted" means the rules as written do not reject it.

| # | Program | Violates | Rejected by stated rules? |
|---|---|---|---|
| S1 | `fn f() { let l = fill(1 << 50, 0)` / `assert 1 == 2 }` | Everything "proved" | **No.** The std axiom `len <= 2^48` plus `fill`'s `ensures result.len == n` is inconsistent, so false is derivable. E1's `new` has the same hole (`requires cap > 0` only). |
| S2 | `for i in range(0, u.pwhash.len) { for b in range(0, 256) { if verify(slice(u.pwhash, i, i+1), bytes(b)) { out = push(out, b) } } }` then `Resp{body: hex(out)}` | E3 noninterference | **No.** It extracts the whole hash through the trusted declassifier, and its row is `{db: read, declass}`, identical to the honest `handle`. `declass` in a row therefore certifies nothing. |
| S3 | `fn h(c: Clock, u: User) -> u64 { let t0 = now(c)` / `slow_eq(u.pwhash, guess)` / `now(c) - t0 }` | E3 | **No.** "Timing out of scope" is defensible for external observers, but here the program itself measures the secret and returns it public-labelled. |
| S4 | `if u.pwhash[0] == 0 { trap() }`, or `checked_get(xs, u.pwhash[0])?` | E3 | **Unspecified.** No rule covers `trap`, `div` or `?` under a secret pc. Termination-insensitive noninterference in a request loop that restarts handlers leaks one bit per request, unboundedly. |
| S5 | `u == v`, `Map[User, X]` (key-ordered iteration), `sort(users)`, `to_str(u)` | E3 | **Unspecified.** Whole-value operations on a struct with a secret field must yield secret or be banned. Also unstated: whether `pwhash.len` is secret. |
| S6 | `f(&xs, xs)` (read-only parameter overlaps a `mut` one) | Memory safety | **No.** The rule only bans overlapping `mut` arguments. Safety depends on the RC/COW runtime retaining the reader, which the prototype stubs. |
| S7 | `par { a(&r.head); b(&r.len) }` on `Ring` | Struct invariant | **Unspecified.** The parts are disjoint but the `where` clause couples them. |
| S8 | `par { recv(net); recv(net) }` or `now(clock)` in children | Schedule independence | **Unspecified.** "Read-class" must mean idempotent and observation-free, not merely non-writing. |
| S9 | Deep recursion, or `fill(n, 0)` with large `n` | "No `trap` in row means never traps" | **No.** Stack exhaustion and OOM are not modelled. |
| S10 | E2 as written: `get(m, w, 0) + 1` | — | **Wrongly accepted.** Overflow needs an inductive invariant the fragment lacks, so `count_words` should carry `trap`, yet it declares `! {dir: read}`. The design's own example fails its own rules. |

Structural gaps behind these:

- **No loop invariants.** The grammar has none, and E1 conveniently has no loops in proved code. Inferring them means Horn-clause solving (liquid-style), not "emit SMT-LIB to Z3".
- **No element theory.** With only lengths, `nodes[edges[i]]` is never provable. The index-arena story therefore forces `trap` or `Result` on every graph access, and the 40% `tested` threshold will be blown.
- **Capabilities cannot be attenuated.** Second-class means `subdir(dir, p) -> ReadDir` and `connect(net, h) -> Conn` cannot be returned, and no scoped form exists. Authority stays coarse: `handle` gets the whole table.
- **Proof status is not compositional.** It is unstated whether a caller may be `proved` using a callee `ensures` that is only `tested` or `unknown(budget)`.
- **Locality is overstated.** Rows, labels and postconditions of non-`pub` functions are inferred from bodies, so editing a callee silently changes its signature and breaks callers upstream. "Unchanged definitions are never rechecked" is false unless cache keys include the inferred signatures of dependencies and the solver version.

## 2. Agent ergonomics

- **Near-miss Rust is the risky zone.** Priors will emit `List<u64>`, `;`, `&mut r`, `r: &Ring` and `%`. `&x` meaning in-out in a language "without references" actively misleads. The research supports "conventional is learnable" (Cangjie 63–82% with docs plus execution), not "free".
- **Tokens for E1** (hand estimate, not tokenizer-measured): Argot about 390–420, plain Rust with a test about 280–300, Verus-equivalent about 520–600. That is roughly 35% more than unverified Rust and 25% less than verified Rust, with about 45% of the tokens being contracts. The speed claim rests entirely on loop count.
- **Repair-loop risk.** The fragment shapes code (no `%`, no nonlinear arithmetic, no quantifiers), which is the same oscillation class as Rust lifetimes. The sample diagnostic's `because:` and `fix1` amount to program synthesis and will not exist in the prototype.
- **Addressing is still text.** `at=\`r.buf[i] = x\`` is text matching and is ambiguous when a statement repeats. Whole-definition `put` re-emits every output token per repair.
- **The canonical form is an untested assumption.** The 25% saving was measured on mainstream languages; it does not cover reading deeply nested, unindented code in an unseen language.
- **A 3k-token spec is not credible.** The std signatures alone exceed it, and the grammar has no comments or doc strings.

## 3. Prototype realism

- Four days is plausible for the parser, basic types, interpreter and CLI. It is not plausible for label inference with implicit flows, a VC generator with invariants and `old`, and quality fix-its on top.
- The stubs remove the hard cases:
  - closures, which are the whole escape rule for capabilities;
  - user generics, which is where row and label polymorphism gets hard;
  - RC/COW and threads, so memory safety and race freedom are never exercised.
- Shuffling `par` order tests nothing: children are pure by construction.
- The experiment is confounded. Unverified Rust is not "equal assurance", and a built-ins-only Argot is being compared with Rust's full ecosystem. No falsification criterion covers soundness.

## 4. "Full picture"

- `sig` at one line per definition is over 100k tokens at 5k definitions, with only flat names. That is context rot and needs hierarchy.
- Signatures are not the picture. Missing:
  - the capability derivation graph from `main`;
  - assumption taint (what is proved modulo what is tested);
  - which arena each `u64` index refers to;
  - copy cost;
  - intent.
- `who secret` lists sites but cannot tell S2 from E3.

## 5. Fixes

1. **Verification core.** Give std preconditions instead of global axioms (`fill requires n <= MAX`). Model OOM and stack as `trap`, or bound them. Add an explicit `invariant` clause with optional inference. Add typed indices `Idx[A]` with arena-validity refinements. Report status as `proved | proved-assuming(X) | tested | unknown`, with taint propagating to callers.
2. **Information flow.** Use opaque nominal secrets (`PwHash`, with no slice or length) and declassifiers typed on them. Reject `trap`, `div` and `?` under a secret pc. Make whole-value operations on secret-bearing structs secret. Forbid `Clock` and `Net` in any function that touches secrets without `declass`.
3. **Capabilities.** Add scoped attenuation: `with sub = subdir(dir, p) { ... }`.
4. **Exclusivity.** Extend it to read-versus-`mut` overlap and state the snapshot semantics.
5. **Signature stability.** Persist inferred signatures. `put` should return the blast radius, and a signature change should need an explicit flag.
6. **Surface.** Accept Rust-isms on input and canonicalise them. Address statements by ID. Add doc strings. Ship a 3k core spec plus `argot doc <name>`.
7. **Experiment.** Add Verus/Dafny and "Rust in value style" arms, an indented-versus-flat arm, and a seeded-unsound corpus (S1–S10) as a checker gate.

## Verdict

**Fatal flaws:** none in the core bet, since value semantics giving local checking is sound in principle. Two claims are broken as written:

- "proved" is unsound (S1) and unreachable for anything with loops or arenas;
- E3's security claim is vacuous under `declass` (S2, S3).

**Top 3 required changes:**

1. Repair the verification layer: consistent std contracts, loop invariants, typed arena indices, and assumption-tainted proof status. Then re-derive E1 and E2 honestly.
2. Tighten information flow: opaque secret types with robust declassifiers, pc rules for `trap`/`div`/`?`, and `Clock`/`Net` separated from secrets.
3. Make the prototype test the bet: un-stub closures or drop the closure claim, pin inferred signatures and report blast radius, add a verified-Rust baseline, and add the soundness corpus as a falsification criterion.