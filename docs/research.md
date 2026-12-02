# Research synthesis: a language only agents write

Compiled 2026-12-02 from three research passes. Confidence labels: **measured** (read in the paper/post), **summary** (from an abstract or search summary, not checked against tables), **background** (general knowledge, not fetched), **claim** (vendor or author assertion with no numbers).

## 1. The four systems named in the brief

### Truss (Bret Taylor, `finiteloop/truss`, announced ~2026-11-30, prototype)
- "A programming language designed for agent-written software." https://github.com/finiteloop/truss
- Unit of packaging is a **contract** (data + functions with verified behaviour). A **provider** implements it and ships a `package.proof`. Clients bind contracts to providers; checking a shipped proof is much cheaper than constructing it.
- Rust/Dafny-shaped syntax: `requires`, `ensures`, `terminates`, `effects`, `old()`, `&mutable`.
- Claims the compiler proves translation preserves observable behaviour; a separate Rust verifier checks linked images; proofs are replayable offline.
- Not stated: solver technology, concurrency model, diagnostics format. No LLM benchmark.
- **Lesson:** pay for the proof once, ship a cheap-to-check certificate; make the contract (not the implementation) the dependency unit and the review surface; keep the trusted checker small and independent.

### Vercel Zero / Zerolang (Vercel Labs, launched 2026-05-15, v0.3.x, experimental)
- https://github.com/vercel-labs/zero, https://zerolang.ai
- Since v0.3.0 **the program is a semantic graph store** (`zero.graph`); `.0` text files are projections for human review. Agents use `zero query` (symbols, node IDs, types, effects, ownership facts, call edges) and `zero patch` (semantic edits guarded by graph hashes; stale or ill-typed patches are rejected before write).
- I/O requires an explicit `World` capability parameter, so signatures reveal effects.
- Every subcommand takes `--json`: one schema, stable error codes (`NAM003`), typed repair metadata, `zero fix --plan --json`. Version-matched agent skills ship with the compiler.
- Explicit allocation, no mature borrow checker, no formal verification. No LLM benchmark; token efficiency is a goal with no measurements.
- Criticisms: "basically Rust", no pretraining data, source model changed every release.
- **Lesson:** graph-as-source with hash-guarded semantic patches removes stale-edit and text-diff failures; stable error codes plus machine-readable repair plans; capabilities in signatures; bundle docs/skills with the compiler. Churn was the cost.

### Lean 4 ("Lean 43" — there is no Lean 43; current is 4.33/4.34)
- Dependently typed language and proof assistant, small trusted kernel, tactic or term proofs, automation (`simp`, `omega`, `grind`), compiles via C, LSP with goal states. (background)
- LLM evidence for mathematics is very strong (AlphaProof; Leanstral 1.5 self-reports 100% miniF2F).
- LLM evidence for *program* verification is weaker: VERINA best model 61.4% correct code, 51.0% sound+complete specs, **3.6% proofs** (measured, https://arxiv.org/abs/2505.23135). Later agentic results reportedly near saturation (summary).
- **Lesson:** a small kernel makes untrusted agent output safe to accept; interactive goal-state feedback is what enables proof search; tactic proofs cost many tokens and are brittle across versions.

### F* (Microsoft Research + Inria, mature)
- ML syntax; dependent + refinement types; user-extensible effect system (Tot, Ghost, ST…); VCs discharged by Z3 plus Meta-F* tactics; Pulse adds concurrent separation logic; extracts to OCaml/F#/C. (background)
- Official tutorial reports agents writing a verified generational GC and verified TLS 1.3, each >100K lines of F*/Pulse (https://fstar-lang.org/tutorial/book/agentic/agentic.html). An expert study found 7–8 verifier-feedback loops per task (https://arxiv.org/abs/2508.02733).
- Pain: SMT flakiness, rlimit/timeouts, opaque failures (background). Humans still choose abstractions and check that the spec matches intent; output volume can exceed review capacity.
- **Lesson:** SMT automation keeps proofs short and token-cheap but makes failures non-local and non-deterministic — an agent language needs deterministic, replayable proof artifacts and explained failed obligations. Effects + refinements in signatures are compact machine-checkable summaries. **Spec review is the human bottleneck**, so specs must be small and separable.

## 2. What agents are good and bad at (evidence)

| Finding | Strength | Source |
|---|---|---|
| Training-data familiarity dominates accuracy; low-resource languages lag. | measured | https://arxiv.org/abs/2308.09895 |
| Alien syntax collapses accuracy: problems solved at 100% in Python score 0–11% in esoteric languages; few-shot does not close the gap. | summary | https://arxiv.org/abs/2603.09678 |
| A *conventional-looking* unseen language is learnable in context: Cangjie zero-shot 3–45%, docs-RAG 40–66%, docs + execution agent 63–82%. | measured | https://arxiv.org/abs/2602.06976 |
| ~94% of compile errors in LLM output are type errors, not syntax; type-constrained decoding halves compile errors. | summary | https://arxiv.org/abs/2504.09246 |
| For strong models, final accuracy is similar across Python/Java/Rust/OCaml; **token cost** differs 1.1–1.7x and comes from error-recovery loops, not program length. | measured | https://arxiv.org/abs/2607.22807 |
| Compiler-feedback repair fixes ~74% of real Rust compile errors but can oscillate. | measured | https://arxiv.org/abs/2308.05177 |
| Dropping formatting saves ~25% input tokens with little accuracy loss; grammar redesign (SimPy) saves 10–13.5% at equal accuracy. | summary / measured | https://arxiv.org/abs/2508.13666, https://arxiv.org/abs/2404.16333 |
| APL-style glyphs lose their advantage because they split into several tokens. | weak (blog) | https://martinalderson.com/posts/which-programming-languages-are-most-token-efficient/ |
| Aggressive compression can raise total session tokens (−17% file, +67% session). | weak | https://arxiv.org/html/2604.07502v1 |
| Obfuscated or misleading identifiers hurt noticeably. | summary | https://arxiv.org/abs/2510.03178 |
| Edit failures are about exact text reproduction: whitespace, ambiguous matches, strict patch grammars, lazy elision. Wrapping code in JSON hurts. | measured | https://aider.chat/docs/unified-diffs.html, https://aider.chat/2024/08/14/code-in-json.html |
| Hash/anchor-addressed edits help weak models a lot; for frontier models the format is less of a bottleneck. | anecdotal, mixed replication | https://stencil.so/blog/the-harness-problem |
| Context rot: reliability drops as input grows, worse with similar distractors. | measured | https://research.trychroma.com/context-rot |
| Repo maps/skeletons cut tokens 25–39% and improve localisation; end-to-end resolve gains are small. | summary | https://arxiv.org/abs/2611.07286 |
| LLM-generated context files slightly reduce success and add 20% cost; minimal human-written ones help ~4 points. | measured | https://arxiv.org/abs/2602.11988 |
| Verification: Dafny 82%, Verus 44%, Lean 27% on vericoding (Lean scaffold had less feedback — confound). | measured | https://arxiv.org/abs/2509.22908 |
| SMT carries much of the load: 40.6% of miniF2F-Dafny verifies with an empty proof. | measured | https://arxiv.org/abs/2512.10187 |
| Compositional proofs remain hard: DafnyBench ~68% vs DafnyComp ~7%. | summary | https://arxiv.org/pdf/2509.23061v1 |
| Content-addressed code helping agents: no measured evidence. | none | — |
| MoonBit (flat top level, interfaces first, semantics-aware sampler): "significant" gains. | claim | https://moonbitlang.com/blog/moonbit-ai |

### Design implications, ranked
1. **Look mainstream.** Familiar-shaped syntax and semantics; novelty goes into the *checker and the interface*, not the glyphs. (strong)
2. **Static types with very fast checking.** (strong)
3. **Design for the repair loop:** precise, machine-readable diagnostics with stable codes and suggested fixes; deterministic results. Loop count is where the tokens go. (strong)
4. **Ship a compact spec + an executable toolchain** the agent can drive; docs + execution beats docs alone by a wide margin. (strong)
5. **SMT-backed auto-active verification in a decidable/inferable fragment** over tactic proofs; keep proof obligations local to a function. (moderate-strong)
6. **Small, local contexts.** Every definition checkable from signatures of what it uses; signature/skeleton views on demand. (moderate-strong)
7. **Drop formatting and ceremony, keep meaningful names and types.** Expect 10–25%; do not chase APL terseness. (moderate)
8. **Tokenizer-aligned lexemes:** ASCII, common tokens, one canonical form. (moderate)
9. **Edits addressed by stable definition identity/hash**, never by reproducing text. (moderate)
10. Prefix-checkable grammar/types to permit constrained decoding. (moderate, research-stage)
11. Interfaces before implementations, flat structure. (weak)
12. Content-addressed definitions. (speculative but cheap, and enables per-definition proof caching)

## 3. Mechanisms for the three guarantees

### Memory
- **Rust ownership/borrowing:** static, no GC, per-function checking; lifetime annotations and graph fights cost tokens and retries.
- **Austral linear types:** use-exactly-once, tiny checker; verbose.
- **Perceus RC + reuse (Koka, Lean 4):** zero annotations, in-place reuse when unique; cycles leak, silent performance cliffs.
- **Hylo mutable value semantics:** no references in the user model, only `let`/`inout`/`sink`/`set` parameter conventions; no lifetimes, fully local checking; graphs need indices/arenas.
- **Vale generational refs:** safe but failure is a runtime trap.
- **Region inference:** needs whole-program analysis.
- **Tracing GC:** zero annotation, no help with aliasing or races.

### Thread safety
- **Rust Send/Sync:** free once ownership exists.
- **Pony reference capabilities:** race-free without locks; six capabilities on every type is a known pain point.
- **Swift 6:** large rule set; actor reentrancy still allows logical races.
- **Structured concurrency:** lexically nested task lifetimes; makes borrowing into children sound.
- **Deterministic fork-join over disjoint/immutable data:** nearly free under value semantics; schedule-independent results.
- **Verona behaviour-oriented concurrency (`when (c1, c2) {…}`):** race-free, deadlock-free, atomic over several resources; research-stage.
- **Erlang isolation:** zero annotations; copy cost, untyped protocols.

### Security
- **Object capabilities (E, Pony, Austral):** no ambient authority; needs memory safety, no global mutable state, gated FFI.
- **Effects as capabilities (Koka rows, Effekt second-class capabilities, Scala 3 capture checking):** the signature shows everything a function can do.
- **WASM component model / WASI:** cheap, language-independent, but per-component.
- **Information-flow types (Jif, FlowCaml):** noninterference; highest annotation burden; declassification is a hole.
- **Content-addressed code (Unison):** exact dependency pinning and per-definition caching of check results.

### Verification layer
- **Refinement types (Liquid Haskell, Flux):** decidable SMT fragments, inferred loop invariants; about half the spec lines of Prusti and ~10x faster checking (author-reported); cannot state deep functional properties.
- **Auto-active SMT (Dafny, Verus, F*):** full specs; instability and timeouts.
- **Dependent types (Lean, Idris):** maximum expressiveness, small kernel, many proof tokens.
- **Proof-carrying code:** untrusted producer ships a certificate, small checker validates — matches an untrusted-LLM author exactly.
- **Property-based testing:** no guarantee, but reuses the same specs and returns concrete counterexamples.

### Prototype targets
Interpreter first (fastest iteration on the checker); WASM/WasmGC next (sandbox and capability imports for free); Cranelift or LLVM later.

### Bundles proposed by the survey
- **A. Value-first:** mutable value semantics + RC, structured concurrency with deterministic fork-join, inferred effect rows as capabilities, liquid refinements with property-test fallback, content-addressed definitions.
- **B. Regions + behaviours + object capabilities:** GC'd immutable-by-default data, isolated regions owned by cowns, BoC `when`, Dafny-style contracts on pure code.
- **C. Maximum assurance:** linear types + linear capabilities, Verus-style SMT, proof-carrying artifacts cached by hash.

## 4. Cross-cutting conclusions
1. Verifier-in-the-loop agents already work at 100K-line scale. The bottleneck is **spec validity and review**, not proof writing.
2. Neither Truss nor Zero has published any LLM measurement. Nobody has shown that an agent-native language beats "Rust/Python + good tooling". **That is the gap an evaluation framework fills**, and the honest null hypothesis to beat.
3. The largest lever is probably not syntax tokens (10–25%) but **repair-loop count and context size per edit**.
4. Stability matters: a language with no training data lives on its bundled spec; churn invalidates it.
