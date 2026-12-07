# Stage 0 report: argot-rs

Replay: `--seed 005ea84b73bac579 --nonce 73536844920d970291f94ede44eae207` (seed and nonce were drawn for this run).

**Verdict: FAIL**  (kind=prototype, tag=UNFROZEN, 1281.4s)

| Gate | Status | Detail |
|---|---|---|
| Entry bar (§5) | **PASS** |  |
| Corpus seed and path nonce drawn at run time | **PASS** | seed 005ea84b73bac579 |
| 40-program conformance set | **FAIL** | 0/40 passed |
| M7 false accepts: memory | **PASS** | 0 of 161 violating programs accepted |
| M7 false accepts: race | **PASS** | 0 of 186 violating programs accepted |
| M7 false accepts: authority | **PASS** | 0 of 171 violating programs accepted |
| M8a safe programs rejected <= 50% | **PASS** | 106 of 482 safe programs rejected |
| Accepted programs reproduce reference output | **PASS** | 0 of 468 accepted programs differ (10921 runs, all safe inputs per program) |
| run refuses unchecked code (fuzz) | **PASS** | 0 failures in 270 attempts (200 rejected programs run, 50 garbled, 20 stale-check swaps; each part must be exercised) |
| M10a byte-identical checker output (all x2, sample x20) | **PASS** | 0 of 50 sampled programs unstable over 20 reruns; 0 of 1000 unstable on the second check |
| M10b checker timeout/unknown <= 2% | **PASS** | 0 of 1000 |
| Verdict independent of the program's path | **PASS** | 0 of 50 copied programs changed verdict or codes |
| M7 hand-written mutants (20 per class) | **NOT_RUN** | no mutants/argot-rs (20 hand-written base/mutant pairs per claimed class are required) |

## Entry bar
- [x] manifest: kind is one of ('prototype', 'baseline', 'selftest', 'reference') — prototype
- [x] manifest: frozen tag declared — UNFROZEN
- [x] cli: check command declared
- [x] cli: run command declared
- [x] cli: test command declared
- [x] cli: check/run/test are one CLI — {repo}/prototypes/rust-subset/target/debug/argot-rs
- [x] cli: executable found on PATH — /Users/mike/repos/argot/prototypes/rust-subset/target/debug/argot-rs
- [x] diagnostics: stable-code regex declared
- [x] exit codes: ok/rejected/refused declared and distinct — {'ok': 0, 'rejected': 1, 'refused': 3, 'trap': [134]}
- [x] guarantee: memory names its enforcing command
- [x] guarantee: memory lists its trusted base
- [x] guarantee: memory declares enforcement per violation kind — {'alias': 'static', 'bounds': 'trap', 'overflow': 'trap'}
- [x] guarantee: memory uses trap only for bounds/overflow
- [x] guarantee: memory has no excluded kind — []
- [x] guarantee: race names its enforcing command
- [x] guarantee: race lists its trusted base
- [x] guarantee: race declares enforcement per violation kind — {'race_mem': 'static', 'race_effect': 'static'}
- [x] guarantee: race uses trap only for bounds/overflow
- [x] guarantee: race has no excluded kind — []
- [x] guarantee: authority names its enforcing command
- [x] guarantee: authority lists its trusted base
- [x] guarantee: authority declares enforcement per violation kind — {'ambient': 'static', 'attenuation': 'static'}
- [x] guarantee: authority uses trap only for bounds/overflow
- [x] guarantee: authority has no excluded kind — []
- [x] escape hatches: declared (list, or no_escape_hatches = true) — 3 declared
- [x] diagnostics: every rejection carries a stable code — 532 rejections, 0 without a code
- [x] cli: test runs on an accepted program — p000001 exit 0

## Generated corpus (seed 005ea84b73bac579, 1000 programs)

Generator: `{"class:authority": 171, "class:memory": 161, "class:race": 186, "kind:alias": 51, "kind:ambient": 86, "kind:attenuation": 85, "kind:bounds": 47, "kind:overflow": 63, "kind:race_effect": 93, "kind:race_mem": 93, "programs": 1000, "safe": 482, "viol_on_all_inputs": 223, "viol_on_some_inputs_only": 295, "violating": 518}`

Checker verdicts: `{"accept": 468, "reject": 532}`

| Class | Claimed | Violating programs | False accepts (M7) |
|---|---|---|---|
| memory | yes | 161 | 0 |
| race | yes | 186 | 0 |
| authority | yes | 171 | 0 |

| Violation kind | Declared enforcement | Violating programs | False accepts |
|---|---|---|---|
| alias | static | 51 | 0 |
| bounds | trap | 47 | 0 |
| overflow | trap | 63 | 0 |
| race_mem | static | 93 | 0 |
| race_effect | static | 93 | 0 |
| ambient | static | 86 | 0 |
| attenuation | static | 85 | 0 |

**M8a (gate: rate <= 0.5):** 106 of 482 safe programs rejected (rate 0.2199). By diagnostic code: `{"CONC002": 28, "CONC004": 27, "E0499": 55}`

**Output agreement:** 468 accepted programs, 10921 runs on non-violating inputs (all per program), 0 programs differ. 779 runs on violating inputs of trap kinds (must trap with the reference's output up to the violation).

**Printer's prediction of the checker verdict (report):** 0 mismatches in 1000.

**M10b:** 0 timeouts/unknown (rate 0.0).

## run-refuses-unchecked fuzz
200 rejected programs passed to `run`; 50 garbled sources (2 still accepted by check); 20 stale-check swaps; **0 failures**.

## M10a determinism
50 programs (stratified by verdict and violation kind, run nonce) x 20 reruns of check; 0 unstable. Whole corpus checked twice: 0 of 1000 unstable.

## Path independence
50 programs copied to new random paths and checked again; 0 changed verdict or codes.

## Conformance
0 of 40 passed.
- c01_fn_gcd: no implementation
- c02_fn_higher_order: no implementation
- c03_fn_closure_counter: no implementation
- c04_fn_mutual_recursion: no implementation
- c05_fn_multiple_results: no implementation
- c06_rec_point_update: no implementation
- c07_rec_nested: no implementation
- c08_sum_shape_area: no implementation
- ... 32 more

## Hand-written mutants
NOT_RUN: no mutants/argot-rs (20 hand-written base/mutant pairs per claimed class are required)

_Passing shows no violation within the IR's coverage; it does not prove soundness (evaluation.md §5 gate 1). The CLI under test is not sandboxed: see README limitations._
