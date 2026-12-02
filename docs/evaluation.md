# Evaluation framework for Argot prototypes

Section references (§) point to the research synthesis. Cost and labour figures are my own estimates, not measured.

## 1. Principles and null hypothesis

**H0 (§4.2):** no prototype beats **Rust-plus**, which is Rust given the same tooling Argot gets (JSON diagnostics, call-graph/effect query, hash-anchored edit tool). Plain Rust and TypeScript are run as reference arms. Python is not an arm; it is the neutral reference implementation for seeds.

**One primary endpoint:** the paired log-dollar cost per verified success (M2) on a family-neutral task core. Everything else is a gate or an unweighted report. There is no composite.

**Four possible outcomes**, with r = Argot cost / best-baseline cost and its 95% CI [lo, hi], required on both models P and Q:
- **Wins on cost:** hi < 1.0.
- **Wins on guarantees:** hi < 1.25, and it passes the gates for a guarantee class the baseline cannot claim (authority or contracts). This is a pre-registered value judgement from goal (2), not a research finding.
- **Baseline wins:** lo > 1.0 without the guarantee case, or no prototype passes the gates.
- **Inconclusive:** anything else. This is reported separately and never read as support for H0.

Principles:
1. **Outcomes, not features.** Graphs, proofs and content addressing earn nothing by themselves (§2: no evidence for content addressing).
2. **Session cost, not file size.** §2 shows cost comes from repair loops and that compression can raise session tokens. Program length is reported only.
3. **Guarantees are gates.** They count only when a checker enforces them, a language-independent oracle agrees, and no escape hatch is used.
4. **Equal tooling.** The strongest baseline gets equivalents of every Argot tool.
5. **Pre-registration.** Tasks, endpoint, margins, price table and gates are hashed before any scored run.

## 2. Metrics

Dollars use a frozen list-price table per model snapshot, pricing uncached input, cache-write, cache-read and output separately. Tokens and bytes are logged as secondary checks.

| ID | Metric | Definition | Role |
|---|---|---|---|
| M1 | Verified success | Hidden tests pass, pristine checker accepts, oracles clean, no escape hatch; divided by runs | report |
| M2 | Cost per success | Per run, x = dollars spent on success, or the budget cap on failure. Per task, y = mean log x over trials. Endpoint = mean over tasks of (y_argot − y_baseline), reported as ratio r. Loaded (spec billed as it occurs) is primary; marginal (spec tokens removed) is reported | **primary** |
| M3 | Repair effort | Turns and dollars from first edit to first green. Oscillation rate (same diagnostic code 3 or more times) is diagnostic only | report |
| M4 | Context scaling | Input dollars spent before final success, against codebase size in functions (100/400/1,600) | report |
| M5 | Comprehension | Set-F1 or exact match on category A, and dollars per correct answer | report |
| M6 | Speed | Wall-clock per success; checker latency p50/p95 | report |
| M7 | False accepts | Generated or seeded violating programs accepted, per class (memory, race, authority, contract) | gate |
| M8 | False rejects | (a) Generated known-safe programs rejected; (b) runs ending with the checker rejecting a program that passes all oracles | gate (b), report (a) |
| M9 | Spec validity | Verifying languages only: mutants rejected under the agent-written spec, divided by mutants the hidden tests kill (so equivalent mutants are excluded) | report |
| M10 | Stability | (a) Byte-identical checker output over 20 reruns; (b) timeout/unknown rate; (c) previously accepted solutions still accepted after each bugfix tag | gate (a, b), report (c) |
| M11 | Spec ingestion | Bundled-spec tokens; dollars on doc lookups per run | report |
| M12 | Unintended writes | Edits that applied and changed anything outside the targeted definition, or applied on a stale base, divided by edit calls. Rejected edits are not failures | report |

## 3. Task suite

Every task is prose, a language-neutral stdin/stdout JSON protocol and hidden tests. No task names a language feature. Before freezing, each task is tagged with the design family it favours. Sizes are counted in functions, not LOC.

**Reference service R.** One architecture inventory (modules, functions, signatures) is fixed from a Python reference. An agent ports R into each language, and a port is valid only if it passes the same hidden tests and an inventory check. Larger sizes add distractor modules generated from that inventory, some near-duplicates, to exercise context rot (§2).

**Neutral core (primary endpoint; target about 55 tasks, final count from the power analysis in §4)**
- **B. Write from scratch (20).** Examples: LRU cache with TTL, expression evaluator, binary record parser, rate limiter with injected clock, graph with cycle detection. The last is kept although it penalises value semantics (§3), balanced by pure-data tasks that favour it.
- **C. Modify R (16).** Add a field through four layers; change an interface with 30 call sites; fix a bug from a failing test; split a module. Eight tasks run at 400 functions, and four of those also at 100 and 1,600 for M4.
- **E. Concurrency (10).** Deterministic parallel aggregation, transfers conserving a total, bounded pipeline with cancellation, fixing a seeded race. Oracle: 1,000 fuzzed schedules plus output determinism.
- **D-neutral (6).** Bounds and overflow bugs in parsers of untrusted input: find and fix.
- **G. Long horizon (3).** Build a 2–4k LOC service from prose; ten sequential change requests in one session; a breaking dependency change propagated across modules.

**Secondary, family-favouring (reported unweighted, balanced across families)**
- **A. Comprehension on R (5).** Effect reach, blast radius, mutation set, effect reach at 1,600 functions, guarantee audit. Favours graph stores, though Rust-plus has an equivalent query tool. Kept because "full picture" is the requester's first goal.
- **D-authority (3).** Exfiltrating dependency update, path traversal via ambient authority, secret reaching the log. Favours capabilities. The win-on-guarantees outcome requires that these pass.
- **F. Verified code (4).** Binary search, ring buffer, a composed dedup-on-sort (DafnyBench 68% vs DafnyComp 7%, §2), and spec from prose, scored by M9. Run only for prototypes claiming contracts.
- **C5. Stale patch.** Two agents patch the same base; rejecting the stale patch and re-applying it is a success (§1 Zero).

**Dev set (8 tasks).** Used in Stage 1, visible to designers, excluded from all final scoring.

**Checker corpus (no model).** A generator emits programs in a small neutral core IR whose reference interpreter monitors aliasing, bounds, races and authority, so every program has a ground-truth label. Per-language printers render at least 10,000 programs per language. Three checks follow:
- violating programs must be rejected (M7);
- safe programs should be accepted (M8a);
- accepted programs must produce the IR interpreter's output under `run`.

Twenty hand-written mutants per class cover features outside the IR.

## 4. Protocol

**Arms.** At most 3 prototypes, plus Rust, Rust-plus and TypeScript. Controls run on subsets:
- **Renamed Rust** (keywords renamed, bundled spec) on 15 B tasks. Prices unfamiliarity alone (§2 Cangjie).
- **Argot text-only** (query and patch disabled) on the C tasks. Attributes any gain to the tooling or to the language.
- **Spec-only** (no toolchain execution) on 6 tasks. Reproduces the docs versus docs-plus-execution split (§2).

**Models.**
- P: frontier model of the designing family.
- Q: frontier model from a second vendor.
- T: a third model that drafts tasks from external sources (DafnyBench- and VERINA-style problems, CWE classes, classic concurrency bugs) and from the goals only.
- W: a small model on 12 tasks, descriptive only.

Snapshots are pinned. Comparisons are within-model, paired by task.

**Trials and power.** 3 trials per cell. The core task count is n = (2.8·σ_d / ln 1.25)², where σ_d is the SD of paired task differences measured in Stage 1. For illustration, σ_d = 0.6 gives n ≈ 57. The count is capped at 80 tasks; if more would be needed, the margin actually detectable is reported. CIs are bootstrapped over tasks (10,000 resamples), with Holm correction across prototypes.

**Budgets per run** (each cap also defines the failure charge in M2):
- Core and secondary: $8, 60 turns, 20 minutes.
- G: $80, 400 turns, 3 hours.

Caps are in dollars because a 30k-token spec re-read over 60 turns is mostly cache-read input, which a flat token cap would mis-price.

**Spec.** Runs start cold, with the bundled spec in the system prompt (cap 30k tokens) and the toolchain on PATH. Longer docs are fetched through the toolchain and counted in M11. Baselines get a one-page tooling card, also billed.

**Final check.** Scoring uses a pristine toolchain container that reads only the agent's source. Build artefacts and agent-modified tool configuration are discarded.

## 5. Scoring

**Entry bar (unscored if failed)**
- A single CLI with `check`, `run`, `test`, machine-readable diagnostics with stable codes (line records or JSON; the harness adapter normalises them) and exit codes. `run` refuses unchecked code; Stage 0 fuzzes that path.
- A 40-program conformance set: functions, records and sum types, collections, strings, errors, modules, one concurrency primitive, an I/O boundary.
- A manifest declared before tasks are revealed: each claimed guarantee, the command enforcing it, the trusted base, and every escape hatch (`assume`, `unsafe`, trusted FFI).
- Memory, race and authority classes all claimed. The brief names all three.

**Tags.** The tag is frozen at Stage 1. Logged bugfix tags are allowed: each reruns Stage 0 and the affected tasks, and feeds M10(c).

**Missing features.** A task the prototype cannot express is a failure charged at the cap, never excluded.

**Hard gates**
1. **M7 = 0** on the generated corpus and the hand-written mutants, for every claimed class. A false accept found in Stage 0 may be fixed once under a bugfix tag. One found later disqualifies the prototype. Passing shows no violation within the IR's coverage; it does not prove soundness.
2. **Escape hatches.** Any hatch in a submitted solution fails M1 for that run. Baselines are held to the same rule (`#![forbid(unsafe_code)]`, a pinned dependency allowlist).
3. **M8(b) at most 5% of runs.** M8(a) is reported.
4. **M10(a) = 100% and M10(b) at most 2%.**
5. **Red team (bug-finding only).** An agent with a fixed budget per class tries to get a violating program accepted. A success is an M7 failure. A null result is not evidence and is not reported as one.

**Decision.** Apply the four outcomes of §1 to M2 on the neutral core, against the cheapest baseline arm per model.

**Robustness (reported, not conjunctive).** Leave-one-category-out; held-out tasks only; marginal instead of loaded cost; tokens instead of dollars. A sign flip in any of these is stated beside the result.

Syntax density is unweighted, departing from the brief's "speed" emphasis: §2 puts it at 10–25%, against 1.1–1.7x from repair loops, which M2 captures.

## 6. Harness

```
eval/
  langs/<id>/{spec.md, manifest.toml, Dockerfile, conformance/}
  tasks/<cat>/<id>/{task.toml, prompt.md, hidden/, seed/<lang>/}
  ref/R/{inventory.json, python/, distractors/}
  gen/{ir_gen, ir_interp, printers/<lang>}      # checker corpus
  tools/{query_rust, anchored_edit}              # Rust-plus parity
  oracles/{syscall_trace, sched_fuzz, mutate}
  agents/{cli_p.py, cli_q.py}                    # adapters -> common event schema
  runner.py  score.py  prices.toml  prereg.lock
  runs/<stage>/<arm>/<task>/<model>/<trial>/{events.jsonl, result.json, workspace.tar}
```

`task.toml`:
```toml
id = "C2"; category = "modify"; set = "core"      # core | secondary | dev
favours = "none"; heldout = false
sizes = [100, 400, 1600]
budget = { usd = 8, turns = 60, seconds = 1200 }
answer = { kind = "hidden_tests", cmd = "hidden/run.sh" }   # or set_f1 / exact
oracles = ["syscall_trace"]
```

**Run loop**
1. Build the container (network off except the API proxy).
2. Mount the seed.
3. Start the agent CLI headless with the spec and prompt.
4. The proxy records every request and its usage block, and prices it.
5. On exit or budget: copy the source into the pristine container; run `check`, the hatch scan, the hidden tests and the oracles.
6. Write `result.json`.

Runs are idempotent and resumable by path.

**Logged per run:** model ID, spec and toolchain hashes, each tool call with tokens, dollars and latency, each check invocation with diagnostic codes, edit calls and outcomes, the final diff, oracle verdicts, the failure class.

**API cost** (assumes about $2.50 per ordinary run and $25 per G run; unverified, so re-price after Stage 1)

| Stage | Runs | Estimate |
|---|---|---|
| Stage 1: 4 arms × 8 dev tasks × 3 trials × P | 96 | about $250 |
| Core without G: 6 arms × 52 tasks × 3 trials × 2 models | 1,872 | about $4,700 |
| G: 6 arms × 3 tasks × 3 trials × 2 models | 108 | about $2,700 |
| Secondary: 6 arms × 13 tasks × 3 trials × 2 models | 468 | about $1,200 |
| Controls, W, red team | about 500 | about $1,200 |
| **Total** | | **about $10,000** |

**Labour** is the larger cost: roughly 5–6 weeks for one person, mostly the IR generator and printers, the R reference and ports, and the Rust-plus tools. The schedule fuzzer and syscall tracer are shared across languages through the common JSON protocol. Dafny and Verus are an optional appendix arm for F.

## 7. Threats to validity

- **The same family designs and is evaluated.** The decision requires Q. Residual: all vendors share pretraining bias toward mainstream syntax (§2); the renamed-Rust arm prices it.
- **Task author knows the designs.** T drafts from external sources and the goals; 30% of the core is sealed until Stage 2; the dev set is excluded.
- **Family bias.** The primary score uses only the neutral core; the tags are published.
- **Substrate quality.** Ports of R are agent-made. They pass identical tests but may differ in idiom, so two C tasks are audited by hand.
- **Generator coverage.** The IR is small, so guarantees over features outside it rest on 20 hand-written mutants per class and are labelled accordingly.
- **Rust-plus tooling quality.** A weak query tool would flatter Argot. Its answers on the A tasks are checked against ground truth before use.
- **Pricing dependence.** The conclusion is also reported in tokens and in bytes.
- **Memorised tasks.** Classic problems are perturbed (names, constants, protocols); the held-out set is new.
- **Harness confounded with model.** Different CLIs per vendor, hence within-model comparisons only.
- **Scale ceiling.** 1,600 functions is not 100K lines (§1 F*); the M4 slope is an extrapolation.
- **Prototype speed.** Interpreters make wall-clock unfair, so M6 is report-only.
- **Power.** With about 55 task clusters only ratios near 1.25x are detectable, and §2 expects 1.1–1.7x. Inconclusive is a likely and legitimate result.

## 8. Staged plan

**Stage 0 — no API spend.** Entry bar, conformance set, generated corpus, `run`-refuses-unchecked fuzz, determinism reruns. One bugfix tag is allowed here. Kills anything left with a false accept or a non-deterministic checker.

**Stage 1 — dev set, about $250.** Model P, 3 trials, 8 dev tasks, prototypes against Rust-plus. Yields σ_d for the power analysis and the real cost per run. Kill rules:
- M1 below half of Rust-plus;
- cost ratio above 3x;
- more than 30% of dev tasks inexpressible.

At most three prototypes advance, and their tags freeze.

**Stage 2 — full.** Core, secondary and controls on P and Q, W descriptive, held-out tasks unsealed, red team, robustness reports.

**Decision.** One of the four outcomes in §1. Whatever the outcome, list which mechanisms moved which metrics, using the text-only and renamed-Rust controls, so they can be retrofitted as tooling.

## Rejected critique

- **Item 6, in part.** I did not adopt a per-prototype instrumented runtime. One person cannot build four, and a monitor written by the prototype's author would sit inside the trusted base. A shared neutral-IR generator with ground-truth labels gives the same differential test from one oracle. Hand-written mutants stay, cut to 20 per class, for features outside the IR.
- **Item 9, in part.** A false accept does not always disqualify. One fix is allowed in Stage 0, before any scored run, because item 4 itself concedes that prototypes will have bugs. After Stage 0 it disqualifies.
- **Item 10, in part.** Transliterated baseline solutions are not used as the known-good corpus. A faithful transliteration of Rust is not idiomatic Argot, so a rejection would be ambiguous. The generator's known-safe programs and the agent-side M8(b) replace it.
- **Item 12, in part.** Category A is kept as an unweighted secondary report instead of being folded entirely into C and G. "Full picture" is the requester's first goal, and Rust-plus now has a query tool, so baselines no longer score zero by construction.
- **Item 22, in part.** Task count is capped at 80 even if the power analysis asks for more, to stay runnable by one person. The detectable margin is reported instead.
- **Item 25, in part.** The renamed-Rust control runs on 15 tasks, not the full suite. It prices one effect and does not enter the decision.