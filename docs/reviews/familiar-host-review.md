# Adversarial review: familiar-host (Rust subset)

Nothing here was compiled or tokenized; exploits are judged against the stated rules, and token counts are estimates.

## 1. Soundness

Memory safety and memory-level race freedom survive, because `rustc` enforces them. The security and determinism claims do not.

**S1. E3 leak through a capturing closure (fatal as written).** `Secret::map` takes a closure, and nothing stops it capturing `&mut`:
```rust
let mut body = String::new();
u.pw_hash.map(|h| body.push_str(h));
Response { status: 200, body }
```
- `rustc` accepts this, given any by-ref or `Clone` path to `map`.
- `SEC002` only catches `format!`.
- `flows` is type reachability, so it still returns empty.
- A captured `&Net` leaks the same way.
- **Fix:** `map` takes a non-capturing `fn(&T) -> U` pointer, and `flows` becomes a real taint pass.

**S2. Signature-derived effects are wrong for higher-order and generic code.** `fn apply(f: impl Fn(&str))` or `fn g<T: Sink>(t: &T)` has no capability parameter, yet `f` or `T` can carry `Net`.
- The signature walk reports these as pure.
- `impl Drop` on a capability-holding struct performs I/O at an invisible point.
- **Fix:** compute effects over monomorphised call graphs, or require a `Pure` marker bound. Ban user `Drop`.

**S3. `par_map` is not schedule-independent.** `par_map(xs, |x| net.send(x))`, or two tasks writing one file through `&Dir`, is accepted if capabilities are `Sync`.
- **Fix:** closures may capture only a `ParSafe` marker (data plus read-only capabilities).

**S4. A `syn` path allowlist cannot see methods.** These are safe, path-free and break stated guarantees:
- `Vec::leak` and `Box::leak` break "no leaks".
- `format!("{:p}", &x)` exposes ASLR addresses and breaks determinism.
- `iter().sum()` wraps silently in release builds.
- `reserve`, `split_at`, `remove(i)`, `/` and `&s[a..b]` all panic.
- **Fix:** a typed method allowlist, each entry with a spec. That needs type information, so it is not a `syn` lint.

**S5. `Untrusted` and `Declass` guarantee little.** `raw.parse(|b| Some(b.to_vec()))` is a pure, proved identity launderer. `Declass` is unscoped, so one token declassifies every secret.
- **Fix:** `Declass<Policy>`, and parsers must return a non-byte validated type.

**S6. Invariants under a flat namespace.** With no privacy, `Ring { buf: vec![], head: 0, len: 0 }` is legal anywhere. The design never says invariants are checked at every literal and field write.

**S7. Smaller breaks.** Runtime-assertion contracts reintroduce panics. Recursion (termination is unchecked) and `vec![0; huge]` abort.

## 2. Agent ergonomics

**Tokens for E1 (estimated).**

| Version | Tokens |
|---|---|
| Argot E1 | about 380–420 |
| Idiomatic Rust, indented, no contracts | about 260–290 |
| Verus equivalent | roughly the same as Argot |

- Contracts are about 35% of the Argot program.
- Canonical form saves under 8% here, since indentation is about one token per line. That is well short of the cited 25%.
- So Argot is about 1.4x plain Rust per program; the bet rests entirely on loop count.

**Repair-loop risk is higher than the design admits.**
- Banning unproven indexing and arithmetic turns every loop into a vericoding task. Verus-shaped tools score 44% against Dafny's 82%, and compositional proofs about 7% (R§2).
- `rustc`'s own suggestions point outside the subset ("add a lifetime", "use `Arc`", "`.unwrap()`"). The rewriter must suppress them or the loop oscillates (R§2, 74% repair with oscillation).
- No reference returns forces clone or callback accessors, which is off-distribution Rust.
- **Fix:** make checked or `get` forms the default with an explicit `Trap` effect, and make proof opt-in.

**Edit cost.** `put` resends the whole definition, and the grammar makes `impl` one item, so a one-line change to `push` re-emits all of `impl Ring`. Fix: address methods individually (`Ring.push@hash`).

**Spec size.** The "one-page delta" is fiction. The real spec is the std method allowlist plus SMT specs (S4), which is hundreds of entries. It must be queryable (`argot view std`), not ingested.

**Inconsistencies.**
- Bare `#[law]` violates the design's own `attr` grammar.
- `ring_matches_vecdeque` is undefined.
- `VecDeque` is not on the allowlist.

## 3. Prototype realism

- **Timeline.** The lint, `argot_std` and CLI fit in 3–4 days. The Z3 VC generator (`&mut self`, `old`, struct invariants, Vec specs) and the `cargo check` span remapper do not.
- **Coverage.** The VC generator handles no loops, so it proves only E1. E2, E3's parser and the held-out tasks go unverified.
- **The bet is not isolated.** With the fast checker stubbed, arm (b) is a Clippy config plus a capability crate plus a CLI. That is exactly the null hypothesis the design names.
- **Fixes:**
  - Add arm (a′): Rust files with the same lint and `argot_std`. This separates the restriction effect from the store and CLI effect.
  - Drop SMT from v0 and use property tests only.
  - Seed held-out tasks with caches, pools and graphs.
  - Score "escaped violations" against S1–S5 as an exploit suite.

## 4. "Full picture"

- `view --sigs` is O(project), and a flat namespace offers no hierarchy to summarise.
- Capability bundling (`Ctx { net, dir, clock }`) collapses every effect set to "everything".
- `flows` answers type reachability, not flow (S1).
- Nothing shows what is not guaranteed. `handle` has no contract at all, and R§4.1 says spec validity is the bottleneck. A per-definition `proved` / `tested` / `unspecified` coverage view is needed, plus the capability wiring graph from `main`.

## Verdict

**Fatal flaws**
1. S1 and S2: the E3 noninterference and effect claims are false under the stated rules.
2. S4: the `syn` lint cannot enforce the no-panic, no-leak or determinism claims.
3. The prototype cannot distinguish Argot from "Rust plus Clippy plus a crate".

**Top 3 required changes**
1. Make label eliminators non-capturing `fn` pointers, compute effects and flows on the typed, monomorphised program (including closures, generics and `Drop`), and add `ParSafe` and a scoped `Declass<P>`.
2. Replace the syntactic lint with a typed, spec-carrying std method allowlist. Make checked or trapping operations the default and proofs optional.
3. Re-scope the prototype: no SMT, per-method `put`, arm (a′) and the exploit suite in the falsification experiment.

Research file: `docs/research.md`