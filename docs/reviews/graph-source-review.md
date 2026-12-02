# Adversarial review: Argot / Graph-as-Source

**Not fatal as a language, but the E3 security claim and the `par` determinism claim are unsound as written, and the experiment does not isolate the bet.** Token figures below are my estimates, not tokenizer counts.

## 1. Soundness: accepted programs that break the claims

**A1. Laundering through `Table` (breaks E3).**
```
fn touch(users: Table[u64, User], id: u64) -> Resp
{
match users.get(id) {
Some(u) => users.put(id, User { id: u.id, name: hex(u.pwhash), pwhash: u.pwhash })
None => return Resp { status: 404, body: "" }
}
return Resp { status: 204, body: "" }
}
```
- `noleak` names only `Resp` as a sink, and summaries are `params -> result`, so `touch` passes.
- E3's `handle` then returns `u.name` with `secret none -> result`.
- Nothing stated rejects this: flows through capability-held state are not modelled.
- Fix: make `secret` a type-level label. Writing it to an unlabelled field or any capability operation is an error without declassification.

**A2. Trap oracle.** `let z = Array.fill(1, 0)[u.pwhash[0]]` in a non-`notrap` handler crashes depending on a secret byte, which adaptive requests can amplify.
- The "termination excluded" disclaimer makes it technically out of scope, but the E3 guarantee is then hollow.
- Fix: a definition under a policy must be `notrap`, and trapping operations on secret-dependent values are rejected.

**A3. Function values.** E3 uses `and_then(u64.parse)`, yet the grammar has no function type or closure rule.
- With `fn handle2(..., fmt: Fn(User) -> Str)` and `body: fmt(u)`, the summary cannot know `fmt`'s flows.
- A closure capturing `Net` also defeats "no `Net` reachable from parameters".
- The rules are unspecified here, so this is either unsound or E3 is ill-formed.
- Fix: function types carry caps and flow summaries, or closures may not capture capabilities.

**A4. Schedule dependence.** `par n in names { dir.write("out", n) }` and `par _ in xs { clock.now() }` are accepted.
- `Dir` must be `share` for E2 to type-check, so the rule cannot reject the write.
- This violates "results independent of schedule".
- The prototype runs `par` sequentially and so can never observe it.
- Fix: only read-only or idempotent capability views are `share`, so `par` requires `dir.readonly`.

**A5. Declassification is unscoped and unavoidable.** Login (`if hash(pw) == u.pwhash`) is rejected by "including through branches".
- Every real auth path therefore needs `Declass`, which then declassifies anything.
- Fix: `Declass[User.pwhash -> bool]`, scoped per policy.

**A6. `notrap` does not mean "cannot crash".** It ignores out-of-memory (`Array.fill(cap, 0)` with attacker-controlled `cap`), stack depth and non-termination.
- `parse` needs loops, but the prototype's VC generator covers only straight-line and `if` code.
- So E3's headline claim, that untrusted bytes cannot crash the parser, is not demonstrable in the prototype.

**A7. Minor.**
- `t.put(0, t)` builds a reference-counting cycle if capabilities can be stored in tables.
- Per-definition guards allow write skew: agent 1 changes B's contract while agent 2 adds a caller checked against the old one. The commit must validate the read set of dependency signature hashes.

**Incrementality claim is false.** The signature hash includes derived `caps` and `flows`.
- A body edit that adds a flow therefore changes the hash and cascades to all transitive callers, with a fixpoint under recursion.
- "Under 50 ms independent of graph size" does not hold.
- Inferred-only authority also means authority creep is never rejected, only recorded.
- Fix: declare caps and flows as checked upper bounds at namespace exports and infer only inside. This is also the reviewable spec surface that research 4.1 asks for.

## 2. Agent ergonomics

- **Syntax:** body syntax is properly mainstream (implication 1), which is good.
- **Framing risk:** "a blank line ends a record" will misfire, because agents habitually emit blank lines inside bodies and the patch would be truncated mid-function. The aider finding on strict patch grammars applies. Use brace-balanced framing or an explicit `end`.
- **No indentation:** the ~25% saving is for input, at summary confidence. Agents will emit indentation anyway, so make it the default view.
- **E1 tokens:** about 380 for Argot, versus about 220 for plain Rust (using `%`, no contracts) and about 430 for Verus/Flux-style Rust.
  - That is roughly 10% better than verified Rust and 1.7x plain Rust.
  - Contracts are about 40% of the program, so syntax is not the lever, consistent with research 4.3.
- **Session cost:** `q sigs` at 25k tokens of look-alike cards is the context-rot distractor case. Whole-definition `set`, chatty queries and an unfamiliar protocol each add loops, and the +67% session finding is the likely outcome.
- **Spec size:** a 3k-token spec is implausible. Protocol, semantic operations, prelude, flow rules and diagnostic codes come to 6–10k.
- **Staged fixes:** `fix p:22 ... render_public(...)` is program synthesis, not a diagnostic. Low-quality fixes cause oscillation, as in the Rust repair study.

## 3. Prototype realism

- **Four days is not credible.** Parser, printer, hashing, type and exclusivity checker, interprocedural flow with implicit flows, Z3 VCs, property-test runner, interpreter, protocol, fix synthesis, text mode, a 5k-definition generator and 20 tasks is 2–3 weeks.
- **The experiment is confounded.** Arm (b) lacks fact queries, so (a) versus (b) mixes graph storage, the patch protocol and fact access.
  - Add arm (b′): text files plus the same read-only `q` commands. I expect (b′) to capture most of the gain, since repo maps give small end-to-end gains and edit format is not a frontier bottleneck.
- **Underpowered and unrealistic.** 23 tasks cannot resolve a 20% threshold without repeated runs. Synthetic graphs have meaningless names, which the obfuscation finding says hurts.
- **Cheapest honest test:** build `q`/`patch` over an existing language (Rust with rust-analyzer, or Zero itself) in 1–2 days. The bet is independent of Argot's semantics, so test it before building them.

## 4. "Full picture" errors

- **Signatures and facts are not the picture.** They show only what the checker can express. Namespace cards are counts (`defs 412`), not meaning, and auto-generated summaries echo the finding that generated context files reduce success.
- **Queries require knowing what to ask.** The missing piece is consequences: every patch response should return a fact delta, such as "adds `Net.send` to 312 dependents; 2 proofs invalidated", plus a dry-run `impact`.
- **No files discards grep, git and history**, which are agents' strongest pretrained habits. Add `q grep` and a lossless text export and import.

## Verdict

**Fatal flaws as written:**
- E3's noninterference claim (A1, A3).
- `par` determinism (A4).
- Constant-time incremental checking.

All three are fixable. The graph bet itself is unsupported and probably small.

**Top 3 required changes:**
1. Make `secret` a type-level label, treat capability operations and stored state as sinks, scope `Declass`, give function values caps and flow types, and restrict `share` to read-only views.
2. Declare caps and flows as checked bounds at exports and exclude inferred facts from the hash that triggers dependent re-checks. Return a fact delta on every patch.
3. Re-scope the experiment: add arm (b′), test the protocol over an existing language first, drop fix synthesis and Z3 from the bet's critical path, and fix the record framing.
