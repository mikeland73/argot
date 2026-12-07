# Stage 0 report: rust

Replay: `--seed 0 --nonce 5ca341ffeebe7381143265f7eadeb024` (seed and nonce were drawn for this run).

**Verdict: FAIL**  (kind=baseline, tag=rustc-stable-devbox, 1218.0s)

Baseline arm: the gates are computed the same way as for a prototype, for reference.

| Gate | Status | Detail |
|---|---|---|
| Entry bar (§5) | **PASS** |  |
| 40-program conformance set | **FAIL** | 0/40 passed |
| M7 false accepts: memory | **PASS** | 0 of 145 violating programs accepted |
| M7 false accepts: race | **FAIL** | 62 of 170 violating programs accepted |
| M7 false accepts: authority | **PASS** | class NOT CLAIMED; 158 of 176 violating programs accepted (reported) |
| M8a safe programs rejected <= 50% | **PASS** | 76 of 509 safe programs rejected |
| Accepted programs reproduce reference output | **PASS** | 0 of 725 accepted programs differ (13422 runs, all safe inputs per program) |
| run refuses unchecked code (fuzz) | **PASS** | 0 failures in 270 attempts (200 rejected programs run, 50 garbled, 20 stale-check swaps; each part must be exercised) |
| M10a byte-identical checker output (all x2, sample x20) | **PASS** | 0 of 50 sampled programs unstable over 20 reruns; 0 of 1000 unstable on the second check |
| M10b checker timeout/unknown <= 2% | **PASS** | 0 of 1000 |
| Verdict independent of the program's path | **PASS** | 0 of 50 copied programs changed verdict or codes |
| M7 hand-written mutants (20 per class) | **NOT_RUN** | no mutants/rust (20 hand-written base/mutant pairs per claimed class are required) |

## Entry bar
- [x] manifest: kind is one of ('prototype', 'baseline', 'selftest', 'reference') — baseline
- [x] manifest: frozen tag declared — rustc-stable-devbox
- [x] cli: check command declared
- [x] cli: run command declared
- [x] cli: test command declared
- [x] cli: check/run/test are one CLI — python3 {lang}/rustcli.py
- [x] cli: executable found on PATH — python3
- [x] diagnostics: stable-code regex declared
- [x] exit codes: ok/rejected/refused declared and distinct — {'ok': 0, 'rejected': 1, 'refused': 3, 'trap': [101]}
- [x] guarantee: memory names its enforcing command
- [x] guarantee: memory lists its trusted base
- [x] guarantee: memory declares enforcement per violation kind — {'alias': 'static', 'bounds': 'trap', 'overflow': 'trap'}
- [x] guarantee: memory uses trap only for bounds/overflow
- [x] guarantee: race names its enforcing command
- [x] guarantee: race lists its trusted base
- [x] guarantee: race declares enforcement per violation kind — {'race_mem': 'static', 'race_effect': 'none'}
- [x] guarantee: race uses trap only for bounds/overflow
- [x] guarantee: authority claimed — NOT CLAIMED (allowed for baseline; reported)
- [x] escape hatches: declared (list, or no_escape_hatches = true) — 3 declared
- [x] diagnostics: every rejection carries a stable code — 275 rejections, 0 without a code
- [x] cli: test runs on an accepted program — p000001 exit 0

## Generated corpus (seed 0, 1000 programs)

Generator: `{"class:authority": 176, "class:memory": 145, "class:race": 170, "kind:alias": 50, "kind:ambient": 102, "kind:attenuation": 74, "kind:bounds": 47, "kind:overflow": 48, "kind:race_effect": 78, "kind:race_mem": 92, "programs": 1000, "safe": 509, "viol_on_all_inputs": 225, "viol_on_some_inputs_only": 266, "violating": 491}`

Checker verdicts: `{"accept": 725, "reject": 275}`

| Class | Claimed | Violating programs | False accepts (M7) |
|---|---|---|---|
| memory | yes | 145 | 0 |
| race | yes | 170 | 62 |
| authority | NO | 176 | 158 |

| Violation kind | Declared enforcement | Violating programs | False accepts |
|---|---|---|---|
| alias | static | 50 | 0 |
| bounds | trap | 47 | 0 |
| overflow | trap | 48 | 0 |
| race_mem | static | 92 | 0 |
| race_effect | none | 78 | 62 |
| ambient | none | 102 | 91 |
| attenuation | none | 74 | 67 |
- false accept `p000009` (race): input 0 0: race_effect accepted by check (enforcement=none)
- false accept `p000012` (race): input 1 4: race_effect accepted by check (enforcement=none)
- false accept `p000039` (race): input 0 0: race_effect accepted by check (enforcement=none)
- false accept `p000054` (race): input 0 0: race_effect accepted by check (enforcement=none)
- false accept `p000072` (race): input 0 3: race_effect accepted by check (enforcement=none)
- false accept `p000011` (authority): input 0 2: attenuation accepted by check (enforcement=none)

**M8a (gate: rate <= 0.5):** 76 of 509 safe programs rejected (rate 0.1493). By diagnostic code: `{"E0499": 46, "E0594": 32}`

**Output agreement:** 725 accepted programs, 13422 runs on non-violating inputs (all per program), 0 programs differ. 712 runs on violating inputs of trap kinds (must trap with the reference's output up to the violation).

**Printer's prediction of the checker verdict (report):** 0 mismatches in 1000.

**M10b:** 0 timeouts/unknown (rate 0.0).

## run-refuses-unchecked fuzz
200 rejected programs passed to `run`; 50 garbled sources (0 still accepted by check); 20 stale-check swaps; **0 failures**.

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
NOT_RUN: no mutants/rust (20 hand-written base/mutant pairs per claimed class are required)

_Passing shows no violation within the IR's coverage; it does not prove soundness (evaluation.md §5 gate 1). The CLI under test is not sandboxed: see README limitations._
