# Argot: design and prototype plan

Nothing here has been built or measured; every number is a target or a cited finding from [research.md](research.md).

## 1. What the research changed

The brief allowed a language humans cannot read. The evidence says not to use that freedom on syntax:

- Alien syntax collapses agent accuracy (100% in Python to 0–11% in esoteric languages), while a conventional-looking unseen language reaches 63–82% with docs and an execution loop.
- Syntax-level token savings are 10–25%. Cost differences between languages are 1.1–1.7x and come from **repair loops**, not program length.
- Reliability falls as context grows, so "seeing the full picture" cannot mean loading everything.

So "agent-only" is spent elsewhere: no files-and-folders model, no formatting, no human-oriented ceremony, edits addressed by definition identity, diagnostics written as machine repair instructions, and guarantees that are checkable from one definition plus the interfaces it mentions. The human role shrinks to reviewing a small trusted surface (specs and declassifiers), which the F* experience identifies as the real bottleneck.

## 2. The common core

Four designs were drafted independently from different angles, attacked by adversarial reviewers, and revised ([designs/](designs/), [reviews/](reviews/)). They converged on the same core. That convergence is weaker evidence than it looks, since all four were written by the same model family from the same research file, but each element also survived a review that was trying to break it.

| Concern | Mechanism | Why |
|---|---|---|
| Memory | Mutable value semantics: no user-visible references or lifetimes; parameters are read-only, in-out, or owned; exclusivity checked per call; hidden reference counting with copy-on-write. Graphs use index arenas. | Every check is local to one function; no lifetime annotations; no cycles, so no leaks. |
| Thread safety | Structured fork-join only (`par for`, `par {}`), results joined in input order. Children may capture immutable data and read-only capabilities; never writers, clocks, network, or randomness. | Data-race freedom and schedule-independent results fall out of the absence of aliasing. |
| Authority | No ambient authority, globals, or user FFI. Capabilities are parameters and are second-class (passed down, never stored or returned). Each function's capability use is in its interface. | The signature shows everything a function can do; a dependency update cannot gain authority silently. |
| Secrets | Opaque types with no operations outside their owning module; every way out is a named declassifier that appears in the interface of each transitive caller. | Noninterference without program-wide flow labels; the security review surface is the list of declassifier bodies. |
| Verification | Contracts (`requires`/`ensures`/invariants) in quantifier-free linear arithmetic, discharged by a pinned, seeded, resource-limited solver. Functional properties that fall outside the fragment are property-tested. Status is `proved`, `checked` (runtime-enforced) or `tested`, never conflated, and nothing is assumed on test evidence. | Hint-free proofs are where agents succeed today; tactic and compositional proofs are where they fail. |
| Edits | One definition at a time, addressed by name, guarded by content hash. Interface-changing edits report their blast radius first. | Removes text-reproduction and stale-edit failures. |
| Diagnostics | Line-oriented records with stable codes, a concrete counterexample, and template-only fixes that can be applied by id. Never code inside JSON. | Repair loops are where the tokens go. |
| Full picture | Budgeted views: module tree, signature-level skeleton with status counts, a definition plus exactly the interfaces the checker needs, reverse edges, the capability derivation tree, and the list of declassifiers. | Bounded context per edit; global questions answered by queries, not by reading. |
| Surface | ASCII, common single-token keywords, meaningful identifiers, one canonical form, lenient parser. | Tokenizer alignment and familiarity. |

Every reviewer found real holes in the first drafts (secret laundering through closures and stored state, a `par` body observing a clock, struct invariants broken through an in-out field projection, an unsound global length axiom, a capability forged in an implementation). The revised rules close the ones found; that is not a soundness proof, which is why the evaluation gates on a generated corpus of violating programs.

**Out of scope for every candidate:** shared mutable state across tasks (caches, pools, long-lived servers with evolving state), hardware timing channels, and proofs of full functional correctness. These are stated limits, and the task suite includes cases that punish them.

## 3. What actually differs: the prototype axes

Because the core converged, the candidates are best understood as positions on four independent questions. Prototyping them as variations on one core, instead of four unrelated languages, means a measured difference can be attributed to a cause.

| Axis | Option 1 | Option 2 | Candidate that argues for each |
|---|---|---|---|
| **Surface** | New compact syntax, Rust/Swift-shaped, ~3k-token spec | A strict subset of Rust that `rustc` accepts unchanged | [value-text](designs/value-text.md) vs [familiar-host](designs/familiar-host.md) |
| **Source of truth** | Text files plus a query/edit CLI | Content-addressed definition graph behind a query/patch protocol; text is only an export | value-text vs [graph-source](designs/graph-source.md) |
| **Assurance default** | Safety obligations must be proved, otherwise the code is rejected | Trapping is a tracked effect; proofs are opt-in | value-text, proof-carrying vs familiar-host |
| **Dependency unit** | Functions with interfaces | Contracts with separately shipped implementations and replayable acceptance records | value-text vs [proof-carrying](designs/proof-carrying.md) |

## 4. Prototypes to build

| # | Prototype | Tests | Smallest build | Killed if |
|---|---|---|---|---|
| P1 | **Value-text**: new syntax, text source, proofs required | Whether local, annotation-light guarantees cut repair loops against verified Rust, at close to plain-Rust cost | Parser, checker, VC generator to Z3, eager-copy interpreter, CLI (`check`, `sig`, `ctx`, `who`, `put`, `fix`). About 6 days. | Costs more than 1.3x plain Rust on value-shaped tasks, or more than 40% of contracts end up runtime-checked |
| P2 | **Rust subset**: hosted on `rustc`, typed allowlist, trap-as-effect | The null hypothesis taken seriously: familiarity plus restriction beats novelty | `rustc` lint driver, small std of capability and label types, diagnostic rewriter, contracts as property tests. 3–4 days. | The restriction does not cut loops by 20% against plain Rust, or banned-idiom errors dominate after three loops |
| P3 | **Graph protocol**: query/patch store with fact deltas | Whether graph-as-source beats text files that have the same fact queries | Phase 0 only: the protocol over an existing Rust codebase using tree-sitter and `cargo check`. 2 days. | It does not beat "text plus the same queries" by 20% in session tokens |
| P4 | **Proof-carrying contracts**: contract/impl split, shipped verdicts | Whether contracts as the dependency unit and replayable acceptance records pay for their tokens | A layer on P1: contract and impl units, refinement obligation, verdict cache. About 5 days after P1. | It does not beat P1 with the contract layer switched off on seeded-bug escapes |

P3 is deliberately a two-day experiment before any language work, because its own author rates the expected effect as small and the research gives it no measured support. If it wins, the store goes under whichever of P1 or P2 survives.

## 5. My recommendation before any data

1. **Build P2 and P3 first.** They are the cheapest (under a week together), they need no new semantics, and between them they answer the two questions most likely to change the plan: does a familiar surface win, and is the graph store worth its churn.
2. **Build P1 next.** It is the design I expect to win on guarantees per token, because it is the only one where memory, race, authority and contract guarantees are all enforced by default with a spec small enough to ingest on every run.
3. **Build P4 only if P1 passes Stage 1.**

The honest prior, given that neither Truss nor Zero has published a single measurement, is that the baseline (Rust with equivalent tooling) wins on cost and the case for Argot is the guarantee classes Rust cannot claim: capability confinement and checked contracts. The evaluation framework is written to report that outcome plainly if it happens.

## 6. Evaluation

See [evaluation.md](evaluation.md). In brief:

- **Null hypothesis:** no prototype beats Rust given the same tooling (structured diagnostics, effect/call-graph queries, hash-anchored edits).
- **One primary endpoint:** dollars per verified success on a design-neutral task core, paired by task, on two models from different vendors. No composite score.
- **Guarantees are gates, not points:** a generator emits thousands of programs with ground-truth labels from a neutral interpreter; a single accepted violating program fails the prototype.
- **Controls** that price unfamiliarity alone (Rust with renamed keywords) and tooling alone (the language with its query/patch tools disabled).
- **Staged:** Stage 0 costs nothing (conformance and soundness corpus), Stage 1 is about $250 on a dev set and kills weak prototypes, Stage 2 is the full run at roughly $10,000 of API spend and five to six weeks of harness work. The Stage 2 figures are the framework author's estimates and should be re-priced after Stage 1.

## 7. Open decisions

- **Evaluation budget.** Stage 0 and Stage 1 are cheap; Stage 2 as written is not. A reduced Stage 2 (one model, core tasks only) is possible at the cost of the cross-vendor check.
- **Implementation language for the toolchain.** The candidate designs propose Python or TypeScript for speed of prototyping; P2 has to be Rust.
- **Shared-state concurrency.** Every candidate excludes it. If servers with evolving shared state are a target, a Verona-style behaviour model is the most promising addition and needs its own design pass.
