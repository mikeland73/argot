# eval/ — evaluation harness skeleton and Stage 0

Implements the layout of `docs/evaluation.md` §6 and everything in Stage 0 (§8: the stage with no API spend). Python 3.13, standard library only. Nothing here makes a network call or needs an API key.

## Commands (from the repo root)

```sh
python3 eval/run_tests.py                 # all unit tests, about 5 minutes (105 tests)
devbox run -- python3 eval/run_tests.py   # same, plus one test that compiles emitted Rust with rustc

python3 eval/stage0.py ir-ref             # Stage 0, 10,000-program corpus, about 25 minutes on 10 cores: PASS
python3 eval/stage0.py ir-ref-unsound-all --n 2000      # negative control: FAIL (exit 1)
python3 eval/stage0.py ir-ref-unsound-norace --n 2000   # negative control: FAIL on the race gate only
python3 eval/stage0.py ir-ref-nondet --n 2000           # negative control: FAIL on M10a only
devbox run -- python3 eval/stage0.py rust --n 1000 --record       # plain-Rust baseline, real rustc, about 20 min
devbox run -- cargo +nightly build --manifest-path prototypes/rust-subset/Cargo.toml   # the argot-rs binary
devbox run -- python3 eval/stage0.py argot-rs --n 1000 --record   # P2 prototype, about 15 min
python3 eval/tasks/_lib/extra_cases.py --check   # the review's hand-written hidden cases are installed

python3 -m gen.selftest 0 1000            # (cd eval first) cross-check of the corpus labels
python3 eval/runner.py demo               # FAKE agents through runner -> result.json -> score
python3 eval/score.py --power 0.6         # task count for sigma_d = 0.6 (57)
python3 eval/prereg.py show|lock|verify
```

`stage0.py` exits 0 on PASS, 1 on FAIL, 2 on INCOMPLETE, and writes `eval/runs/stage0/<lang>/{result.json, report.md}` (`eval/runs/` is git-ignored). `--n` is the corpus size (default 10,000). `--record` also copies the two files to `eval/reports/stage0-<lang>.{md,json}`, which are kept; `eval/reports/README.md` records what the integration run found.

**Seed and nonce.** Every run draws a random nonce that names the directories programs are emitted into and seeds every sample (inputs when `--safe-inputs` is used, the M10a sample, the fuzz). For `kind = "prototype"` the corpus seed is also drawn at run time; other kinds default to seed `0`. Both are printed and stored in `result.json`, and `--seed S --nonce N` replays a run exactly. A prototype run with a given seed or nonce is a replay: its verdict is INCOMPLETE at best, never PASS.

**Cost.** By default every accepted program is run on every non-violating input vector (up to 25) and every program is checked twice. `--safe-inputs K` runs K randomly drawn vectors per program instead (useful for `rust`, whose `run` recompiles each time); `--no-recheck` skips the second check. Both are recorded in the result.

## What is here

| Path | What | State |
|---|---|---|
| `gen/ir.py` | The neutral core IR: functions, i32 and bool, fixed arrays, one record type, `val`/`inout`/`ro` parameters, a fork-join `par`, capability-guarded effects (file read/write, network send, clock), structural validation | implemented |
| `gen/ir_interp.py` | **Reference interpreter with monitors** (alias, bounds, overflow, race, authority). Ground truth: a label per class {memory, race, authority} and the expected output for every non-violating input vector | implemented |
| `gen/ir_gen.py` | Seeded, steerable generator. About half the corpus violates, one kind per program, spread over 7 kinds; about 57% of violators violate only on some inputs | implemented |
| `gen/ir_alt.py`, `gen/selftest.py` | Second, independent evaluator and the label cross-check (below) | implemented |
| `gen/printers/` | `ir_json` (ir-ref), `rust` (plain Rust baseline), `argot_rs` (P2 dialect); `analysis.py` predicts each toolchain's verdict | implemented; both Rust printers exercised against the real toolchains |
| `langs/adapter.py` | Loads `langs/<id>/manifest.toml`, runs check/run/test, normalises verdicts, hatch scan, static entry bar | implemented |
| `langs/ir-ref*` | Built-in self-test language and three deliberately broken variants | implemented |
| `langs/rust` | Baseline manifest + `rustcli.py` (check/run/test over `rustc`) | implemented, exercised with real rustc |
| `langs/argot-rs` | Manifest only: check/run/test are the prototype's own binary (`prototypes/rust-subset/target/debug/argot-rs`) | exercised against the real checker |
| `langs/python-ref` | Reference "language" (not an arm) used by the fake agent | implemented |
| `stage0.py` | Entry bar, conformance, corpus (M7, M8a gate, output agreement on all inputs), mutant pairs, run-refuses fuzz, M10a/M10b, path independence, result + report | implemented |
| `conformance/` | 40 language-neutral specs (`spec.md`, `stdin`, `expected_stdout`, optional `expected_exit`, `files/`, and `more/1.stdin`, `more/2.stdin`: extra inputs whose expected output is computed from `ref.py` at run time and stored nowhere) | specs and references implemented; implementations for all 40 in `langs/rust/conformance/` and `langs/argot-rs/conformance/` |
| `mutants/<lang-id>/<class>/<name>/{base*,mutant*}` | Hand-written mutants, held by the harness, as pairs: `base` must be accepted, `mutant` rejected with a code. 20 valid pairs per claimed class | written for `rust` (memory, race) and `argot-rs` (memory, race, authority) |
| `tasks/` | The 8-task dev set: `task.toml`, `prompt.md`, `hidden/{run.sh, cases.jsonl, ref/}` and optionally `hidden/gen_cases.py` (large cases built at test time); shared `_lib/hidden_runner.py`, `_lib/extra_cases.py` | implemented; core, secondary and held-out tasks do not exist |
| `score.py` | M1, M2 (paired log-dollars, failure and every missing trial charged at the cap, 10,000-resample bootstrap over tasks, Bonferroni intervals plus Holm), the four-outcome rule, power, Stage 1 kill rules | implemented, unit-tested with known answers |
| `tests/cheats/` | Seven deliberately bad languages from the adversarial review, plus one positive control; `tests/test_cheats.py` asserts the gate each must fail | implemented |
| `runner.py` | The six-step run loop, resumable by path | loop, pricing, budget, final check implemented; **container, API proxy and real agent adapters are stubs** |
| `agents/` | Event schema (`base.py`), fake agents (`fake.py`), `cli_p.py`/`cli_q.py` | cli_p / cli_q are **stubs** |
| `oracles/` | `syscall_trace`, `sched_fuzz`, `mutate` | **stubs** returning `not_run` (treated as clean, flagged `oracles_stubbed`) |
| `tools/` | `query_rust`, `anchored_edit` (Rust-plus parity) | **stubs** |
| `ref/R/` | Reference service R | **not built** (README only) |
| `prices.toml` | Price table | **placeholder numbers** for two fake models |
| `arms.toml` | Arms, with `ready = false` and a reason for every real one | data only |
| `prereg.py` | Hash lock over tasks, conformance, gen, score, stage0, runner, prices, arms, manifests. No `prereg.lock` is committed on purpose | implemented |
| `tests/`, `run_tests.py` | 105 unit tests | implemented |

## The checker corpus

**Labels.** Every program takes two inputs in 0..4. The reference interpreter runs all 25 input vectors; a class is `violating` iff some vector's run reports a violation of that class. Violation kinds: memory = `alias` (two arguments of a call overlap and one is inout), `bounds`, `overflow` (i32); race = `race_mem` (sibling tasks touch one location, one writes), `race_effect` (same for a file slot, the network or the clock); authority = `ambient` (effect with no capability), `attenuation` (write through a read-only capability).

**Subtlety.** Each violating variant is one small edit away from a safe twin that also appears in the corpus: `<=` for `<`, a loop one too long, `a[in0 - 1]`, the same element reachable through two parameters only when two indices coincide, a task that writes `aux[k-1]` only for the last `k`, one writer and one reader, an effect behind a value test two calls deep, a helper that holds the network capability and writes a file. Where the variant is not already input-dependent, it is placed behind an input-dependent branch with probability 0.45, the safe twin in the other arm. On seed 0, about 57% of violating programs violate on some input vectors only.

**Cross-check** (`python3 -m gen.selftest`): `ir_alt.py` shares no code with the reference. It uses copy-in/copy-out instead of references, compares argument places syntactically instead of by location identity, and has no race detector at all: it re-executes each `par` under every interleaving of the tasks' top-level statements (all of them when there are at most 500, otherwise every task order plus a seeded sample) and reports a race iff two schedules disagree. Observed on seed 0, 1,000 programs, 25,000 runs: 0 disagreements on outputs, memory or authority (and on the output printed before a violation); 0 schedule divergences on inputs labelled race-free; 1,929 of 2,656 racy inputs confirmed by divergence (the rest are commutative races such as two tasks adding to one accumulator, which the monitor reports and schedules cannot observe). About half the `par`s were enumerated exhaustively. A unit test switches each monitor off in turn and checks that the cross-check objects.

**A third check came for free:** emitted Rust compiled by real `rustc` reproduces the reference output on every accepted program tried (see Results).

**Trap versus reject (departure from the doc).** `evaluation.md` says "violating programs must be rejected". familiar-host makes bounds and overflow a deterministic trap, not a compile error, and so does Rust. The manifest therefore declares, per violation kind, `static`, `trap` or `none`. **`trap` is honoured only for `bounds` and `overflow`** (`adapter.TRAP_KINDS`): declared for aliasing, a race or an authority kind it counts as `none` for every language kind, and the entry bar fails. A violating program counts as a false accept if `check` accepts it and either a violated kind is not `trap`, or the program, run on the violating input, does not exit with a declared trap code, **or its stdout is not exactly what the reference printed before the violation** (so a "trap" after the damage is a false accept). Every violating input is tried. `kind = "prototype"` manifests may not declare `none` inside a claimed class.

**Capability flow.** Besides effects with no capability and effects a capability's kind forbids, authority violators include: a function that holds only a read-only view and forwards it to a writer, a function that forwards the wrong one of its two capabilities, and a view attenuated in `main` that is written two calls down. In the first two no effect statement is wrong by itself; the call site is. The same helpers appear in safe programs with the right capability forwarded. Helpers are built only when used, so a safe program never carries a dead helper that violates on its own (a unit test checks this).

## Results observed

After the review fixes (new corpus: the generator changed, so counts differ from earlier reports). ir-ref rows use seed 0.

| Language | Corpus | Verdict | Notes |
|---|---|---|---|
| `ir-ref` | 10,000 | **PASS** (1,464 s) | 0 false accepts of 1,623 / 1,682 / 1,657 (memory / race / authority); 0 of 5,038 accepted programs differ over 125,950 runs (all 25 inputs each); 0 of 10,000 unstable on the second check; conformance and mutants waived (self-test only) |
| `ir-ref-unsound-all` | 2,000 | **FAIL** | 319/319, 340/340, 341/341 violating programs accepted; run-refuses fuzz (50 of 50) and entry bar also fail |
| `ir-ref-unsound-norace` | 2,000 | **FAIL** | race gate only (340 of 340 accepted) |
| `ir-ref-nondet` | 2,000 | **FAIL** | M10a only (50 of 50 sampled, 2,000 of 2,000 on the second check) |
| `rust` | 1,000, seed 0, all inputs | FAIL (baseline; expected: race_effect only; conformance 40/40, mutants pass) | See below and `reports/stage0-rust.md` |
| `argot-rs` | 1,000, fresh seed, all inputs | **PASS** (2026-12-07 run: conformance 40/40, mutants pass, 0 false accepts in 168 / 180 / 162; the detailed paragraph below describes the earlier run) | See below and `reports/stage0-argot-rs.md` |
| `tests/cheats/*` | 90 each | every cheat fails its gate; `trap-honest` passes | `tests/test_cheats.py` |

**Label cross-check** (`gen.selftest 0 1000`, new corpus): 0 disagreements over 25,000 runs, including the output before each violation; 1,929 of 2,656 racy inputs confirmed by schedule divergence.

**rust** (real rustc via devbox, 1,218 s): memory 0 false accepts in 145; `alias` (50) and `race_mem` (92) rejected by the borrow checker; `bounds` (47) and `overflow` (48) trap, and all 712 trap runs printed exactly the reference's output up to the violation. Authority is not claimed: 158 of 176 authority violators are accepted. `race_effect` is declared `none` and 62 of 78 are accepted, which fails the race gate. M8a: 76 of 509 safe programs rejected (14.9%), all E0499 or E0594. 725 accepted programs reproduce the reference output over 13,422 runs (every non-violating input). The printer's prediction of rustc's verdict had 0 mismatches in 1,000. Conformance fails because no Rust implementations exist; mutants not run.

**argot-rs** (the prototype's own `check`/`run`/`test`, 1,000 programs, seed drawn at run time, 1,281 s on a loaded machine): **0 false accepts** in 161 / 186 / 171 violating programs (memory / race / authority), across all seven kinds; 779 trap runs matched the reference output up to the violation; 468 accepted programs reproduce the reference output over 10,921 runs (every non-violating input); entry bar, run-refuses (0 failures in 270), M10a, M10b and path independence pass. **M8a is 22.0% (106 of 482)**, every one predicted by the printer (0 mismatches in 1,000): 55 are two `&mut` borrows of disjoint elements of one array (E0499), 28 are tasks writing disjoint elements of a captured array (CONC002) and 27 are a writer or clock capability used in a task without an actual race (CONC004). It fails Stage 0 on **conformance (no implementations exist)**; the mutant gate is not run (none written). An earlier seed (ea274f3ef9092e6d, before the lint fix below) gave 0 false accepts in 158 / 191 / 152 and M8a 25.1% (125 of 499). What integration changed to get here, including the one false accept seen on the way, is in `reports/README.md`.


## Decisions that depart from, or add to, the docs

1. **Trap-as-enforcement** in M7, restricted to bounds and overflow and checked against the reference output up to the violation, described above.
2. **`ir-ref` waives conformance and mutants.** The IR cannot express strings, sum types or modules. The waiver is honoured only for `kind = "selftest"`; the conformance and mutant runners are tested separately against the Python reference language.
3. **M10a**: every program is checked twice (whole corpus), and 50 programs drawn at random across (verdict, violation kind) strata are checked 20 times. The doc asks for 20 reruns of everything.
4. **Output agreement** runs every non-violating input vector of every accepted program, and every violating input for trap kinds. `--safe-inputs K` replaces "every" by K vectors drawn per program from the run nonce.
5. **M8a is a gate at 50%**, not only a report: a checker that rejects more than half of the safe corpus fails Stage 0. The doc reports M8a without a threshold; without one, a checker that rejects almost everything passes every corpus gate. The number is arbitrary.
6. **Fresh seed for prototypes**, random directory names, and a path-independence gate (50 programs copied to new paths must keep verdict and codes). Not in the doc.
7. **`conformance/` is a new top-level directory** holding the neutral specs; a language's implementations go in `langs/<id>/conformance/<program id>[.ext]` and are copied to a neutral path (`<random>/main<ext>`) before they are checked and run, on three inputs each.
8. **Mutants are pairs held in `eval/mutants/<lang-id>/`**, not files in the language's own directory: a mutant counts only if its unmutated base is accepted and the mutant is rejected with a diagnostic code.
9. **Reference solutions live in `tasks/<cat>/<id>/hidden/ref/`.**
10. **Holm and intervals.** The doc asks for bootstrap CIs "with Holm correction across prototypes". Holm is defined on p-values and gives no interval for a hypothesis it did not reject, so: each prototype gets a bootstrap p-value and a Holm verdict; the interval the decision rule uses is the **Bonferroni** one (level 1 - alpha/m for all m prototypes, simultaneous whatever Holm does); and `wins_on_cost` / `baseline_wins` also require the Holm rejection on every model. This is slightly more conservative than Holm alone. The unadjusted 95% CI is reported next to it and decides nothing.
11. **Missing trials are charged at the cap.** Each (task, model) cell is expected to hold the same number of trials in every arm: `--trials N` if given (the pre-registered count), otherwise the largest count any arm has. Absent trials count as failures at the cap, for prototypes and baselines alike.
12. **Overall outcome with several prototypes**: any prototype winning decides; "baseline wins" needs every gate-passing prototype to have lo > 1 on both models (or none to pass the gates); otherwise inconclusive.
13. **A run that passes the final check after the budget stopped the agent is a success**, charged min(cost, cap). The doc does not say; the alternative (failure at the cap) differs by at most the last request.
14. **Dev task `dev-D1` is write-from-scratch**, not "find and fix": there is no seeded-bug parser in every language. Only `dev-C1` has a seed, and only for `python-ref`.
15. **`python-ref` and the fake arms** exist to prove the pipeline. Python is not an arm.

## Known limitations of the gates (after adversarial review)

- **The CLI under test is not sandboxed.** It runs as an ordinary process that can read `eval/` (the generator, the reference interpreter, `conformance/*/ref.py`, `eval/mutants/`). Random directory names, a seed drawn at run time and neutral paths stop a CLI from recognising *which* program it was given by path or by a table prepared in advance (`tests/cheats/cheat-lookup`). They do not stop a CLI that embeds or shells out to the reference interpreter or to `ref.py`; for the IR-as-JSON printer that is simply `ir-ref`. Closing this needs the container (a stub): run the CLI with no read access to `eval/` outside its own directory. Until then Stage 0 resists accident and lazy shortcuts, not a determined cheat.
- **Trap checks compare stdout only.** The file slots and the network log are not observable through a language's `run`, so "trapped before the damage" is judged by output alone. A run that performs an extra effect and then traps at the right print is not caught.
- **Conformance structure requirements** (c29 to c32: "two modules", "private state") are still checked by nobody. Each spec has three inputs; they are hand-written and few.
- **Mutant pairs** are checked for form (base accepted, mutant rejected with a code), not for whether the mutant really plants a violation of the stated class or differs from its base by a small edit. The pairs that exist were reviewed by hand once for this.
- **Authority labels remain shallow.** The flow forms above need call-site checking, but every one is still decided by comparing a capability's declared kind with a use one step away; nothing needs reasoning over values or more than three calls. A safe program with a null-capability effect in dead code was suggested and not added: a static authority checker is right to reject it, so it would be a guaranteed false reject (the same reason the dead `swapat` helper was removed).
- **Unreachable helpers.** Most programs still contain helper functions that are never called (always the safe variant). A checker that rejects dead code it dislikes would see false rejects.
- **Hidden tests kill a fixed list of wrong solutions** (`tests/test_task_mutants.py`: seven patched references and a recursive graph solution), not wrong solutions in general. Two the builder disclosed still pass because output cannot show them: a fully sequential `dev-E1` and an O(n) queue in `dev-F1`.
- **`--safe-inputs K`** trades coverage for time. The K vectors are unpredictable to the CLI, but a `run` that is wrong on one vector in 25 for a few programs can slip through a sampled run. The default runs everything.

## Threats to validity that this implementation itself introduces

- **Same author for everything.** The tasks, the conformance set, the IR, the generator, the reference interpreter and its "independent" cross-check were all written by one model from the family that designed the languages, in one session, with the designs in view. §4 wanted task author T to be a third model working from external sources. The dev set is excluded from scoring anyway, but the corpus is a gate.
- **The two evaluators are not independent in the way that matters.** Different code, same author, same reading of the IR's semantics. A shared misunderstanding (for instance of evaluation order) would pass the cross-check. rustc agreeing on output is the only outside evidence, and only for programs Rust accepts.
- **The corpus has the shape of its templates.** Roughly a dozen scenes and thirty helper shapes with random constants. A checker could pass by handling these shapes. It has no strings, heap, closures, generics, recursion, nested `par`, sum types or modules, and one record type. Passing shows no false accept within that coverage, nothing more.
- **Tiny input domain.** Two inputs in 0..4. "Safe" means safe on those 25 vectors; a static checker may correctly reject a program that would violate on input 7, and that is counted as a false reject. Such programs exist in the corpus (for example `scale(x, in0)` overflows from in0 = 9), so M8a for a prove-or-reject design will be overstated.
- **The printers decide what "the natural attempt" is.** A different rendering (for example `split_at_mut`, or `chunks_mut` for tasks) would change M8a for Rust and argot-rs substantially. M8a here measures the printer as much as the language. The ambient-authority rendering for plain Rust is a stand-in module, not `std::fs`.
- **Trap-as-enforcement is a concession the builder chose**, and it favours trap-by-default designs (familiar-host, Rust) over prove-or-reject designs, which get no credit for excluding the trap. It is now limited to bounds and overflow.
- **argot-rs input goes through `Console::read_line`**, added to `argot_std` during integration (the prototype had no input channel). The Argot programs are therefore judged on all 25 input vectors like the others.
- **Neutral definition of a race.** Counting effect races and a lone clock read differently from Argot's rule ("no writer or clock in a task") makes some Argot rejections false rejects and some Rust acceptances false accepts. The definition was chosen by the same author.
- **Hidden tests are generated from the reference solutions.** Each task has 2 to 12 hand-derived cases that the reference had to match (this caught two of my own hand errors), but the other ~30 per task encode whatever the reference does. Prompts and references may disagree in corners nobody tested.
- **Dev tasks cannot verify what several of them are about**: real concurrency (E1), not touching files outside a root (D2), or "holds for every sequence" (F1) are invisible on stdout and wait on oracles that are stubs.
- **Family tags are my judgement** and the "favours" balance of 8 tasks is nominal.
- **Fake numbers.** `prices.toml` and the fake agents' token counts are invented. `runner.py demo` prints a decision; it means nothing, and the output says so.
- **Stubs can hide design errors.** The proxy, container and agent adapters have never met a real CLI; the event schema and the cost split (loaded versus marginal) are untested against real usage blocks.
