# Attack on the Argot evaluation framework draft

§ = research synthesis. Each item is problem → fix.

## Unrunnable or internally broken
1. **The token budget kills every prototype.** A 30k spec in the system prompt re-read over 60 turns is about 1.8M cache-read tokens, against a 600k cap. The Stage 1 kill rule (loaded M2 > 3x Rust) fires for the same reason. → Budget and M2 in list-price dollars (cache-read, uncached and output are priced differently), with tokens as a secondary report.
2. **Human labour is the real cost, not the $5k.** The draft implies R in 6 languages at 3 sizes, 30 task seeds × 6, about 300 corpus programs per language, and a schedule fuzzer and race oracle per prototype. That is months for one person. → 3 prototypes + Rust + TypeScript; generate the corpus (item 6); build oracles into one shared reference-interpreter harness; make Dafny/Verus an optional appendix.
3. **G1 is 2–4k LOC, but A and C need 5k and 20k.** Agent-built R also differs per language, so A and C are not paired. → Fix one architecture inventory (modules, functions, signatures) from a neutral reference; each port must pass the same hidden tests; scale by adding distractor modules from that inventory; size by function count, not LOC.
4. **"Any change reruns everything" is unaffordable**, because prototypes will have bugs. → Allow logged bugfix tags: rerun Stage 0 plus the affected tasks.
5. **M10(c) is unmeasurable under a frozen tag.** → Drop it, or script one spec revision (§4.4).

## Soundness gates passable while unsound
6. **0/60 hand-written mutants proves little.** The rule of three assumes i.i.d. draws from the adversary's distribution, and a 5% bound is not soundness anyway. → Differential fuzzing: at least 10k generated programs that the checker accepts, run under an instrumented runtime (alias, bounds, race and authority monitors). Any violation is a false accept.
7. **Escape hatches.** `assume`, `unsafe`, trusted FFI, or a weakened spec can pass both the checker and the tests. → Final check runs from a pristine toolchain outside the agent's control; any hatch in a solution fails M1; the manifest lists the trusted base.
8. **Checker and runtime can diverge**, so the checked artifact is not the one that runs. → `run` must refuse unchecked code; fuzz that path.
9. **"Struck and rescored" makes overclaiming free.** → A struck class disqualifies, or carries a fixed penalty.
10. **The M8 good corpus is author-written**, so it is trivially accepted. → Use transliterations of baseline solutions that pass the oracles; weight the agent-side M8.
11. **Red team is an LLM attacking a language it has never seen.** A null result is not evidence. → Keep it as bonus bug-finding, not a gate.

## Metrics that are gamed or reward the wrong thing
12. **"Guarantee strength" (20) and M5 (15) score features**, contradicting Principle 1. Baselines score zero or NaN by construction. A1, A3 and A5 are answered by one `query` call. → Report both unweighted. Guarantees are gates only. Comprehension counts through C and G outcomes.
13. **Tool parity is contradicted.** Argot gets query and patch commands; baselines get shell. → Add a baseline-plus arm: Rust with an equivalent call-graph/effect query and hash-anchored edit tool. It is the real H0 (§4.2).
14. **M12 penalises correct stale-patch rejection** (§1 Zero). → Count only unintended writes; in C5, rejection is a success.
15. **M3 is gameable** by merged diagnostics or by not running check. → Count turns and dollars to green; make oscillation diagnostic-only.
16. **M2 is unstable.** Zero successes gives infinity, and the ratio is heavy-tailed. → Paired log-dollars per task, with failures charged at budget.
17. **M4 "first correct edit" is unobservable.** → Dollars read before final success, against size.
18. **M9 has no equivalent-mutant control** and is undefined for baselines. → Report only within verifying languages.

## Task bias
19. **D1–D3 favour capabilities, F favours SMT, B3 penalises value semantics, A favours graph stores.** → Tag each task with the family it favours before freezing. The primary score uses a neutral core (B, C, G, D4, E). Family-favouring tasks are secondary and balanced one per family.
20. **Smoke tasks leak to designers.** → Declare them a dev set and exclude them from final scoring.
21. **Q drafts the tasks, is evaluated on them, and red-teams.** → A third model or external sources draft the tasks.

## Statistics
22. **Effective n is about 30 task clusters.** §2 says accuracy is similar across languages and cost differs 1.1–1.7x, so M1 (weight 30) will tie and a normalised composite of six ratios adds noise. → One pre-registered primary endpoint (item 16). Set the task count from smoke-stage variance to detect 1.25x; expect 60–80 small tasks × 3 trials rather than 30 × 5.
23. **The win condition is a conjunction** (CI, 80% Dirichlet, leave-one-out, both models, held-out) with very low power. Underpowered acceptance of H0 is not evidence. → Pre-register an equivalence margin and report "inconclusive" separately from "baseline wins".
24. **W on 12 tasks cannot separate anything.** → Descriptive only.

## Missing controls
25. **Novelty versus design.** → Add a keyword-renamed Rust arm with a bundled spec, to price unfamiliarity alone (§2 Cangjie).
26. **Mechanism attribution.** → Run Argot with query/patch disabled (text files only) on the C tasks.

## The three changes that matter most
1. **Replace the composite with one primary endpoint**, paired log-dollars per verified success on a family-neutral task core, sized by a power analysis from smoke variance; everything else is a gate or an unweighted report.
2. **Add the baseline-plus arm** (Rust with equivalent query, anchored-edit and JSON tooling) and price everything in dollars with the cached spec handled correctly; otherwise the result is confounded and the budget is infeasible.
3. **Make soundness gates adversarial and mechanical**: generated-program differential fuzzing under an instrumented runtime, an escape-hatch ban, and a pristine final check, instead of 60 hand-written mutants and an LLM red team.
