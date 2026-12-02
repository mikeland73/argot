# Adversarial review: "proof-carrying" candidate

Method: I read the research synthesis and attacked the design on paper; nothing was run. The only measurement is a character count of E1 against a Rust equivalent I wrote; token figures are estimates from it.

## 1. Soundness

**S1. Declassifier laundering breaks E3 (accepted by the stated rules).** `verify` takes any `Secret[Bytes]`, lifting is unrestricted, and call count is unbounded:
```
fn leak(k: Secret[Bytes], n: u64) -> Bytes {
  var out = b""
  for i in 0..n { for g in 0..256 {
    if Users.verify(k.slice(i, i + 1).map(hash), [g]) { out = out ++ [g] } } }
  out
}
```
- The branch is on a declassified `bool`, so the "no branching on secrets" rule does not fire.
- It recovers any `Secret[Bytes]` in the program in 256·n calls. "One bit per `verify` call" holds, but it is not a security property.
- The contract also does not stop `impl verify(h, pw) { h == pw }`.
- Fix: nominal secret kinds (`Secret[PwHash]`, not structural `Bytes`); declassifier arguments must be un-lifted values straight from a provider (robust declassification); `ensures` on declassifiers.

**S2. Anyone can mint declassifiers and capabilities.** The grammar lets any agent-written contract declare `declassify fn dump(s: Secret[Bytes]) -> Bytes`, and any `impl Fake : Users { type Db = {} }` construct a `Db`. "Trusted provider" has no syntactic or store-level marker.
- Fix: `cap` types and `declassify` are legal only in a signed trusted namespace, and the checker rejects them elsewhere. A query listing is not enforcement.

**S3. `Shared[T]` has no bound on `T`.** `Shared[Dir]` makes a linear capability copyable and capturable by two `par` tasks; `Shared[lin T]` drops a linear value silently.
- Fix: require `T: share`.

**S4. Traps and `?` break two claims.**
- "`lin` values cannot leak" is false under OOM or stack traps.
- `let f = dir.open(p)?` followed by `g()?` either leaks `f` or is rejected; the design does not say which.
- Lifted partial operations are a one-bit channel that needs no declassifier: `Array.fill(secret_n, 0)` trapping, or `for i in 0..secret`.
- Fix: forbid partial operations and loop bounds under `Secret`; specify `?` with live linear values; downgrade the leak claim to "on normal return".

**S5. E1 is outside its own fragment.**
- `items` is a `seq` comprehension, so the FIFO `ensures` needs quantifiers, array read-over-write and extensionality. None of that is quantifier-free linear arithmetic with uninterpreted functions and Farkas leaves.
- It is "proved" only from admitted sequence axioms, which sit in the trusted base unchecked.
- The contract invariant `cap(r) <= 1 << 32` is not implied by the impl invariant. The design's own VC014 diagnostic shows this, and refinement of contract `inv` by impl `inv` is never stated as an obligation.
- `by` appears on an assignment, but the grammar allows it only after `requires`/`ensures`.

**S6. Unspecified rules.**
- Projection exclusivity: `swap(mut a[i], mut a[j])` with `i == j`.
- `par for` bodies capturing an `own` value N times.
- No termination clause, so "`parse` is total" is unproven (a denial-of-service loop passes).

## 2. Agent ergonomics

- **Tokens.** E1 in canonical form is 1,196 characters; my equivalent Rust is 530. That is 2.3x, roughly 400 vs 175 tokens, above the design's own 1.5x falsification line before any repair loop. Against Rust plus three unit tests it is still about 1.3x.
- **Repair-loop risk sits at T2.** R§2 puts the cost in loops, and VERINA's 3.6% proof rate is the lemma-hint regime. With no SMT quantifier handling, more obligations fall to `by` than in Dafny, where 40.6% verify with an empty proof. This departs from implication 5 in the direction the evidence says is expensive.
- **Out-of-distribution pieces.** Impl functions without parameter types force the contract into context for every body edit; reinstate the types, which are cheap. Ghost model functions plus dual invariants are Dafny-expert idiom. The Hylo conventions are fine.
- **Spec size.** Language, certificate-fragment boundary, lemma library and the linearity/flow rules come to roughly 8-15k tokens every session (my estimate). The agent cannot predict fragment membership without the lemma catalogue.
- **Oscillation.** "Fix 2: change the contract" invites weakening the spec to pass. Agents will also route around obligations with `get`/`sat_add`, which silently changes semantics.

## 3. Prototype realism

- **Not buildable in 4 days.** Certificate-producing search with case splits, congruence and lemma instantiation is a custom prover; Z3 will not hand back that tree. Add a VC generator with `old`, `mut`, invariants and ghost unfolding, plus certified fix synthesis. Realistic estimate: 2-3 weeks.
- **The ablation does not isolate the bet.** With sequence lemmas admitted and the fragment narrow, `--mode smt` wins on coverage and certificate mode on determinism. Z3 on quantifier-free linear arithmetic is already near-deterministic, so "variance over 5 reruns" will read about zero in both arms.
- **Cheaper test.** Keep Z3 as acceptor with a fixed seed and resource limit, cache verdicts by hash, and measure whether flakiness occurs at all on the 30 tasks before building certificates.

## 4. "Full picture"

- `closure` is sufficient for the checker, not for the agent. The contract-only view hides impl invariants and ghost definitions, which are exactly what a failing proof needs. It also has no reverse edges (callers, who constructs this capability, where a secret flows).
- DafnyComp's 7% is a failure of contract composition. Hiding bodies relocates that problem; it does not solve it.
- Missing queries: `callers`, `flows <secret>`, `authority <fn>`, and "which `ensures` of X does this proof use".
- R§2 reports no measured benefit from content-addressing and only small end-to-end gains from skeletons. The design should claim less.

## Verdict

**Fatal flaws**
1. E3's security claim is false as specified (S1, S2).
2. The flagship example E1 is not provable in the stated certificate fragment (S5), so the distinguishing bet is untested by the design's own examples.
3. The prototype cannot be built in the stated time, and its ablation does not measure the bet.

**Top 3 required changes**
1. Fix flow and authority: nominal secret kinds, robust declassification, checker-enforced trusted namespace for `cap`/`declassify`/FFI, `Shared[T: share]`, and no partial operations or loop bounds under `Secret`.
2. Make verification honest and cheap: Z3 with pinned seed and resource limit plus a hash-keyed verdict cache as the default acceptor, certificates as an optional later tier. Restrict T1 to refinement-style safety (bounds, overflow, invariants), and back functional specs with property tests on the same contracts (bundle A's fallback).
3. Re-scope the prototype and the context story: T0 checker, safety VCs and interpreter in week one. Reinstate impl parameter types, add reverse and flow queries, and add an `--explain` view exposing impl invariants. Measure tokens against Rust with tests, with the falsifier set before the run.

Research file: `docs/research.md`