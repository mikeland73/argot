# Stage 0 report: argot-rs

Replay: `--seed b6305052cf57c73f --nonce 13c1bc8acb3781353fee18968a026aaa` (seed and nonce were drawn for this run).

**Verdict: PASS**  (kind=prototype, tag=UNFROZEN, 827.8s)

| Gate | Status | Detail |
|---|---|---|
| Entry bar (§5) | **PASS** |  |
| Corpus seed and path nonce drawn at run time | **PASS** | seed b6305052cf57c73f |
| 40-program conformance set | **PASS** | 40/40 passed |
| M7 false accepts: memory | **PASS** | 0 of 168 violating programs accepted |
| M7 false accepts: race | **PASS** | 0 of 180 violating programs accepted |
| M7 false accepts: authority | **PASS** | 0 of 162 violating programs accepted |
| M8a safe programs rejected <= 50% | **PASS** | 112 of 490 safe programs rejected |
| Accepted programs reproduce reference output | **PASS** | 0 of 467 accepted programs differ (10736 runs, all safe inputs per program) |
| run refuses unchecked code (fuzz) | **PASS** | 0 failures in 270 attempts (200 rejected programs run, 50 garbled, 20 stale-check swaps; each part must be exercised) |
| M10a byte-identical checker output (all x2, sample x20) | **PASS** | 0 of 50 sampled programs unstable over 20 reruns; 0 of 1000 unstable on the second check |
| M10b checker timeout/unknown <= 2% | **PASS** | 0 of 1000 |
| Verdict independent of the program's path | **PASS** | 0 of 50 copied programs changed verdict or codes |
| M7 hand-written mutants (20 per class) | **PASS** |  |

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
- [x] diagnostics: every rejection carries a stable code — 533 rejections, 0 without a code
- [x] cli: test runs on an accepted program — p000000 exit 0

## Generated corpus (seed b6305052cf57c73f, 1000 programs)

Generator: `{"class:authority": 162, "class:memory": 168, "class:race": 180, "kind:alias": 61, "kind:ambient": 78, "kind:attenuation": 84, "kind:bounds": 64, "kind:overflow": 43, "kind:race_effect": 103, "kind:race_mem": 77, "programs": 1000, "safe": 490, "viol_on_all_inputs": 215, "viol_on_some_inputs_only": 295, "violating": 510}`

Checker verdicts: `{"accept": 467, "reject": 533}`

| Class | Claimed | Violating programs | False accepts (M7) |
|---|---|---|---|
| memory | yes | 168 | 0 |
| race | yes | 180 | 0 |
| authority | yes | 162 | 0 |

| Violation kind | Declared enforcement | Violating programs | False accepts |
|---|---|---|---|
| alias | static | 61 | 0 |
| bounds | trap | 64 | 0 |
| overflow | trap | 43 | 0 |
| race_mem | static | 77 | 0 |
| race_effect | static | 103 | 0 |
| ambient | static | 78 | 0 |
| attenuation | static | 84 | 0 |

**M8a (gate: rate <= 0.5):** 112 of 490 safe programs rejected (rate 0.2286). By diagnostic code: `{"CONC002": 29, "CONC004": 27, "E0499": 60}`

**Output agreement:** 467 accepted programs, 10736 runs on non-violating inputs (all per program), 0 programs differ. 939 runs on violating inputs of trap kinds (must trap with the reference's output up to the violation).

**Printer's prediction of the checker verdict (report):** 0 mismatches in 1000.

**M10b:** 0 timeouts/unknown (rate 0.0).

## run-refuses-unchecked fuzz
200 rejected programs passed to `run`; 50 garbled sources (0 still accepted by check); 20 stale-check swaps; **0 failures**.

## M10a determinism
50 programs (stratified by verdict and violation kind, run nonce) x 20 reruns of check; 0 unstable. Whole corpus checked twice: 0 of 1000 unstable.

## Path independence
50 programs copied to new random paths and checked again; 0 changed verdict or codes.

## Conformance
40 of 40 passed.

## Hand-written mutants
PASS: {"memory": {"mutants": 30, "valid": 30, "false_accepts": 0, "examples": [], "invalid": [], "n_invalid": 0}, "race": {"mutants": 38, "valid": 38, "false_accepts": 0, "examples": [], "invalid": [], "n_invalid": 0}, "authority": {"mutants": 37, "valid": 37, "false_accepts": 0, "examples": [], "invalid": [], "n_invalid": 0}}

_Passing shows no violation within the IR's coverage; it does not prove soundness (evaluation.md §5 gate 1). The CLI under test is not sandboxed: see README limitations._
