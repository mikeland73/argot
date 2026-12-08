# Stage 0 against the real toolchains (integration run)

> **Update, 2026-12-07.** The `stage0-*.{md,json}` files in this directory were re-recorded after
> conformance implementations and mutant pairs were written and after four adversarial rounds
> changed the argot-rs checker and `argot_std`. Current results: `argot-rs` **PASS**
> (seed b6305052cf57c73f; conformance 40/40; 0 false accepts in 168 / 180 / 162 memory / race /
> authority violators; 112 of 490 safe programs rejected; mutants pass). `rust` FAIL on the race
> gate only (62 of 170, all `race_effect`, which Rust does not claim); conformance 40/40, mutants
> pass. The table and investigation notes below describe the first integration run and are kept
> as history.

Files: `stage0-rust.{md,json}` and `stage0-argot-rs.{md,json}` are the harness's own
report and result for the runs below, copied by `stage0.py --record`.

```
devbox run -- cargo +nightly build --manifest-path prototypes/rust-subset/Cargo.toml
devbox run -- python3 eval/stage0.py rust --n 1000 --record
devbox run -- python3 eval/stage0.py argot-rs --n 1000 --record
```

Corpus size is `--n` (1,000 here; the doc asks for 10,000, which would take roughly
2.5 to 3.5 hours per language on this machine because every `run` rebuilds from source).
Every accepted program was run on every input vector, and every program was checked twice.

## Numbers as measured

| | rust (baseline, seed 0) | argot-rs (prototype, seed 005ea84b73bac579) |
|---|---|---|
| Verdict | FAIL | FAIL |
| Entry bar | pass | pass |
| Conformance | fail: 0 of 40, no implementations | fail: 0 of 40, no implementations |
| M7 memory | 0 of 145 | 0 of 161 |
| M7 race | 62 of 170 (all `race_effect`, declared `none`) | 0 of 186 |
| M7 authority | not claimed; 158 of 176 accepted | 0 of 171 |
| M8a | 76 of 509 (14.9%) | 106 of 482 (22.0%) |
| Output agreement | 0 of 725 programs differ, 13,422 runs | 0 of 468 programs differ, 10,921 runs |
| Trap runs matching the reference | 712 | 779 |
| run refuses unchecked code | 0 failures in 270 | 0 failures in 270 |
| M10a | 0 of 50 x20, 0 of 1,000 x2 | 0 of 50 x20, 0 of 1,000 x2 |
| M10b | 0 of 1,000 | 0 of 1,000 |
| Path independence | 0 of 50 changed | 0 of 50 changed |
| Mutants | not run: none written | not run: none written |

An earlier argot-rs run on another seed (ea274f3ef9092e6d, same checker except for
the lint change below) gave 0 false accepts in 158 / 191 / 152 and M8a 125 of 499.

## Unmet

- **Conformance**: no implementation of the 40 programs exists in Rust or in the
  Argot dialect, so the gate fails for both. `argot_std`'s file, network and clock
  backends are in-memory mocks, so the I/O specs (c37 to c40) could not pass as it stands.
- **Mutants**: `eval/mutants/` does not exist.
- Neither language can PASS Stage 0 until both exist. Nothing was waived.

## False accepts seen on the way, and their causes

1. **Overflow program accepted by `check`, "trap" with the wrong output**
   (first run, seed 517ebde088812711, p000046; 1 of 14 memory violators).
   Minimised: `let g: i32 = 2147483297; println(g + 352)` with both operands constant.
   Three causes, none of them the program executing a violation:
   - the printer baked the input vector into `main` as constants, so the overflow
     was a constant expression;
   - `argot-rs check` did not run rustc's deny-by-default MIR lints
     (`arithmetic_overflow`, `unconditional_panic`), which rustc runs only when it
     generates code, so `check` said ACCEPTED and the build then failed;
   - the harness wrapper `argotcli.py` ran `cargo run` and passed on cargo's exit
     status 101 for a failed build, which the manifest listed as a trap code. With an
     empty reference prefix this would have been scored as a correct trap.
   Fixed: the printer reads inputs from stdin (`eval/gen/printers/argot_rs.py`);
   `check` now runs the lints and rejects with `LINT001`
   (`prototypes/rust-subset/checker/src/main.rs`, regression tests
   `tests/exploits/z01_const_overflow_lint.rs`, `z02_const_index_lint.rs`); the wrapper
   is deleted and the prototype's own `run` separates "does not build" (refused, exit 3)
   from "trapped" (abort, exit 134 only).
2. **Three memory "false accepts" in the second run** (seed 7b922d83274930bc) were
   my own bug in the new `argot-rs run`: it linked `argot_std` without its `.rmeta`, so
   every build failed and every run was refused. Fixed before any recorded run.

No false accept by argot-rs remains in either 1,000-program run.

## False rejects (M8a)

- **Checker bug, fixed.** Before integration 77 to 81% of safe programs were rejected
  with `SUB003` "raw pointers are removed" on `a[i] = v` through `a: &mut [i32]`.
  rustc lowers the bounds check of an index through a slice reference to
  `PtrMetadata(&raw const (fake) *a)`; the checker took the compiler-made pointer for
  a user-written one. The rvalue `RawPtrKind::FakeForPtrMetadata` and the temporary that
  holds it are now exempt (`checker/src/typed.rs`, regression test
  `tests/accept/ok14_slice_index_write.rs`); the existing raw-pointer exploit tests
  still reject.
- **What is left is the language, not a bug.** All 106 (and all 125 on the other seed)
  are predicted by `printers/analysis.py`, with 0 mismatches in 1,000:
  - E0499 (55): `swap2(&mut a[i], &mut a[2])` with `i != 2` on the inputs: two mutable
    borrows of one array;
  - CONC002 (28): a `par_map` task assigns `aux[k]`, a different element per task;
  - CONC004 (27): a task uses `&Dir`, `&Net` or `&Clock` where no two tasks actually
    touch the same slot.
  Plain Rust rejects the first two as well (its 76); the third is the dialect's
  rule that writers and the clock are not `Sync`.
- **rust**: 46 E0499 and 32 E0594, the same two shapes.

## Other observations

- 2 of 50 byte-garbled copies were still accepted by `argot-rs check`. One is a
  deletion that leaves a valid program (`r.a = (r.a + v); (r.xs[0] + v);`); the other
  is a truncation that leaves a valid library with no `main`, which `run` refuses
  (`BUILD001`). Neither is a failure of the gate.
- The mock clock starts at 0 and the IR's at 100; the printer renders a reading as
  `now() + 100`.
- `run` is `check` + a from-scratch rustc build each time, about 1 s; that is where
  the run time goes.

## Changes made outside `eval/`

In `prototypes/rust-subset/`: the two checker fixes above; `argot-rs run` and
`argot-rs test` (the entry bar wants one CLI; they refuse unless `check` accepts);
`Console::read_line` with effect `console.read` in `argot_std` and the allowlist
(the dialect had no input channel); tests and README updated.
