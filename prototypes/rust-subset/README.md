# P2: Argot as a strict subset of Rust ("familiarity-max hosted dialect")

Prototype of `docs/designs/familiar-host.md`. An Argot program is a Rust program
that `rustc` accepts unchanged; the guarantees come from what is removed, from a
small trusted std (`argot_std`), and from a **typed** checker that runs inside
`rustc` after type checking.

Toolchain: `rustc 1.102.0-nightly (852931e6d 2026-12-01)` (the nightly installed
in devbox; `rust-toolchain.toml` pins the channel). Everything, including
`argot_std` and the examples, is built with that nightly.

## Layout

| Path | What |
|---|---|
| `argot_macros/` | proc-macro crate: no-op `#[requires] #[ensures] #[invariant] #[law] #[no_trap] #[parser]`. Each leaves a marker the checker finds after expansion. No dependencies. |
| `argot_std/` | capabilities (`Dir`/`DirRead`, `Net`, `Clock`, `Console`, `Exit`, `Table`/`TableRead`, minted only by `root()`), `Status`, `Secret<T, P>`, `Declass<P>`, `Untrusted<T>`, order-preserving `par_map` (a trapping task traps the call with the trap of the lowest failing index, one record). `root().dir` is the real working directory, confined to it; the console is the real stdin / stdout / stderr; `Net`, `Clock`, `Table` and `Root::mem_dir()` are in-memory. `#![forbid(unsafe_code)]`. |
| `checker/` | the `argot-rs` binary: CLI (`cli.rs`) and rustc driver (`main.rs`, `lex.rs`, `typed.rs`, `allow.rs`). |
| `examples/e1_ring`, `e2_wordcount`, `e3_handler` | the design's E1-E3 as crates with a `main` and tests. |
| `tests/exploits/` | 194 attack programs (S1-S7 from the review, plus memory / race / authority / secret-leak / invariant attacks; `x*` are the first adversarial reviewer's repros, `y01`-`y18` variants written while fixing them, `y19`-`y47` the repros and variants of the second adversarial round, `w01`-`w04` those of the third, `v01`-`v19` misuses of the exit status, stderr, raw stdin and the real directory, `v20`-`v24` the repros and variants of the fourth adversarial round). Each names its expected code on an `// expect: REJECT CODE` line. Four attacks were on a wrong *report*, not a wrong verdict (`y19`, `y20`, `y25`, `y29`): they say `// expect: ACCEPT` and pin the corrected report with `// expect-effects:` lines. Nine attack `argot-rs test` (`// mode: test`: the test configuration must be refused, exit 3, nothing run). Eleven are accepted programs judged by their *run* (`w01`, `w02*`: schedule-dependent traps; `v14`-`v18`: path traversal, symlink escapes, reserved exit statuses; `v20`: the error of a directory operation as an existence oracle; `v24`: output before a trap; `// mode: run` or `// mode: test-run`, with `// stdin:`, `// expect-exit:`, `// expect-stdout:`, `// expect-stdout-is:`, `// expect-stderr:`, `// expect-stderr-lacks:`): the runner executes them 12 times, each time in a fresh working directory built from `// fixture-file:` / `// fixture-dir:` / `// fixture-symlink:` lines, requires one outcome (exit status, stdout, stderr) and checks `// expect-file:` / `// expect-no-file:` afterwards. |
| `tests/accept/` | 21 safe programs that must be accepted (false-reject check), some with `// expect-effects:` assertions; `ok17`-`ok21` are also run (`// mode: run`). |
| `tests/run.py` | the test runner. |

## Commands (from the repo root)

```
# build everything
devbox run -- cargo +nightly build --manifest-path prototypes/rust-subset/Cargo.toml

# the whole suite: exploits rejected with the right code, accept programs and
# examples accepted, effect assertions, determinism (each check run twice), put
devbox run -- python3 prototypes/rust-subset/tests/run.py

# unit tests of argot_std and the examples; run an example
devbox run -- cargo +nightly test --manifest-path prototypes/rust-subset/Cargo.toml -p argot_std -p e1_ring -p e2_wordcount -p e3_handler
devbox run -- cargo +nightly run  --manifest-path prototypes/rust-subset/Cargo.toml -p e3_handler

# the CLI (a target is a crate directory with src/main.rs or src/lib.rs, or one .rs file)
A=prototypes/rust-subset/target/debug/argot-rs
E=prototypes/rust-subset/examples
devbox run -- $A check $E/e3_handler
devbox run -- $A view  $E/e1_ring --sigs [--prefix Ring]
devbox run -- $A query $E/e2_wordcount effects count_words
devbox run -- $A query $E/e3_handler flows --from User.pw_hash
devbox run -- $A query $E/e3_handler parsers
devbox run -- $A put   <target> Ring.push@<hash> < new_definition.rs
devbox run -- $A std   Vec          # the queryable allowlist, with effects
devbox run -- $A run   <target>     # check, then build and execute (stdin and exit status passed through)
devbox run -- $A test  <target>     # check, check again as built for tests (--test), then build and run the #[test] functions
```

`run` and `test` (added during Stage 0 integration) check the program first and
refuse with exit 3 and nothing on stdout unless it is accepted. They then build
that exact source with the pinned rustc into a fresh temporary directory, so no
stale artefact can run. `run` builds with `-C panic=abort` and overflow checks:
a trap is an abort, exit 134. If rustc refuses to build a program that `check`
accepted, `run` refuses with `E BUILD001`, exit 3.

`check`, `view`, `query` and `run` analyse and build the program without the
test configuration: `#[cfg(test)]` items and `#[test]` functions are not part
of it (rustc strips them) and are not checked. `test` builds a different
program, the one with those items in it, so it runs the whole check a second
time on that configuration (`--test`) and refuses with exit 3 unless it is
accepted too. Test code is held to the same rules as any other code (the
allowlist, no ambient authority, effects, labels). The only
differences: the items rustc's test harness generates are skipped (only the
compiler can produce their spans), and `root()` may also be called in the body
of a `#[test]` function. That makes a `#[test]` function an entry point like
`main`, with the same two rules: it may not be called or used as a value
(`CAP003`; only the harness runs it), and it must return `()` (`AMB001`).
Exploits `y30`, `y45`-`y47`, `v22`, `v23`.

`test` runs the `#[test]` functions one at a time, in name order (libtest's
`--test-threads=1`; `RUST_TEST_*` variables are removed from the environment).
Each test may mint a `Root`, and all of them share the process's stdin and
stdout, so libtest's default thread-per-test would be concurrency outside
`par_map`. Exploit `w01`.

`argot-rs` needs `cargo` on `PATH` (it asks cargo for the `argot_std` metadata
artifact), so run it through `devbox run`. Exit status: 0 accepted, 1 rejected,
2 usage or setup error; for `run`/`test`, 3 refused and 134 trap. `run` passes
the program's own exit status through: 0 when `main` returns `()`, otherwise the
`Status` it returns, which can never be 3, 101 or 126-255 (see "Added for the
Stage 0 conformance specs"). The program runs in the caller's working
directory, which is what `root().dir` is.

## Output

Line-oriented text records, never code inside JSON:

```
E CONC004 broadcast@976295ad 2:17
at: s3_par_map_net.rs:6:17
have: par_map(xs, |x| net.send("host", x));
rule: a par_map task may capture only data and read-only capabilities (DirRead, TableRead); write and nondeterministic capabilities are not Sync (rule 5)
hint: attenuate before the par_map (`let ro = dir.read_only();`) and capture `&ro`; ...
rustc: E0277 `std::cell::Cell<()>` cannot be shared between threads safely

check: REJECTED 1 diagnostics [CONC004]
```

`E <code> <definition>@<content hash> <line in definition>:<column>`. Records are
sorted by position; repeats of one code and rule inside a definition are folded
into an `also:` line. The output is a pure function of the source file (the
runner checks byte equality across two runs). `rustc`'s own errors are rewritten
into the same shape; its help lines are dropped, because they point outside the
subset ("add a lifetime", "use Arc"), and replaced by an Argot hint where one is
known.

## How a check runs

1. **Lexical pass** (`lex.rs`, `rustc_lexer`) on the raw file, before `rustc`:
   keywords and attributes that are removed. Reported even if the program does
   not type-check. Sound for keywords, because a keyword cannot be renamed and
   user macros are banned, *provided the tokens are the ones rustc sees*. rustc
   removes three things from the crate root file before lexing: a byte order
   mark, a shebang line, a frontmatter block. `lex::file_tokens` does the same
   preprocessing in the same order and rejects each (`SUB018`). The typed pass
   cross-checks: every definition rustc reports must start at a token the
   lexical pass saw (`LEX001`), and every source file of the crate must be the
   one file that was lexed (`SUB016`).
2. **`rustc` front end** up to type checking, with `argot_std` as the only
   available dependency.
3. **Typed pass** (`typed.rs`) in the `after_expansion` callback. It forces type
   checking of every body, then reads the MIR that `rustc` builds directly from
   the typed program (`mir_built`). At that level every call, method, operator
   impl, closure, macro expansion, `?`, `for` loop and format argument is
   resolved to a definition, and every bounds / overflow / division check is an
   explicit `Assert`. Nothing has been optimised away, and borrowck has not yet
   consumed it.
4. **`rustc` analysis** continues (borrowck, `Send`/`Sync`, privacy). Its errors
   are mapped to Argot codes in `cli.rs`. Nothing is code-generated.

A program is ACCEPTED only if all four stages finish with no diagnostic. A crash
or an unfinished stage is reported as `E INTERNAL` and rejected.

## Rule-to-code mapping

| Design rule | Where | Codes |
|---|---|---|
| 1. Typed allowlist | `allow.rs` (table: ~740 items with effects, type constructors, removed areas); `typed.rs` `Collector::check_use`, `check_ty`, `check_expansion` | `STD001` item or type not allowlisted (names the nearest allowed item), `STD002` macro not allowlisted, or imported under another name (`check_use_tree`), `AMB001` ambient authority (`std::fs/net/env/process/time/io`, `println!`, a `main` that returns anything but `()` or `argot_std::Status`, a `#[test]` function that returns anything but `()`), `DET001` hash collections |
| Removed features | `lex.rs`; re-checked on types in `typed.rs` `structural_checks`, `check_ty`, `visit_rvalue` | `SUB001` unsafe, `SUB002` extern, `SUB003` raw pointers and pointer casts, `SUB004` statics, `SUB005` thread_local, `SUB006` user `Drop`, `SUB007` dyn, `SUB008` user macros, `SUB009` async, `SUB010` closures / fn pointers stored or returned, `impl Trait` returns, `SUB011` explicit lifetimes, `SUB012` references in fields, `SUB014` attributes / cfg / derives outside the subset, `SUB015` union, `SUB016` out-of-line modules and any second source file in the build, `SUB017` raw identifiers (`r#name`), `SUB018` byte order mark / shebang line / frontmatter block, `LEX001` rustc and the lexical pass disagree about the token stream (fail closed) |
| 2. Trap is an effect | `Site::Assert` and allowlist trap kinds, summed by `Cx::walk_body`; `Cx::check_no_trap` | `NOTRAP001` may trap, `NOTRAP002` recursion, `NOTRAP003` latent / unknown callee, `NOTRAP004` reaches the `proc.exit` effect |
| 3. Effects over the typed call graph | `Cx::walk_body / walk_use / active_args`: a monomorphising walk from each function, `Instance::try_resolve` at every trait call, `latent(T)` where a type parameter cannot be resolved | shown by `view --sigs` and `query effects`; `CAP001` `root()` outside the body of `main` (a closure in `main` counts as outside), `EFF001` a user `impl fmt::Write` that has effects or may trap, `CAP002` forged capability (from rustc privacy), `CAP003` `main` or a `#[test]` function called or used as a value, an item imported as `main`, a second item named `main`, `CAP004` an `argot_std` function used as a value instead of called, `EFF900` could not analyse (fail closed) |
| 4. Sealed labels | privacy in `argot_std`; `Cx::check_specials` traces the argument of `Secret::map` / `Untrusted::parse` to a named function | `SEC001` map argument not a named, effect-free, trap-free fn, `SEC002` Display/Debug/Eq/field of a Secret, `SEC003` wrong-policy `Declass`, `SEC004` parse argument not a `#[parser]` fn, `SEC005` Untrusted opened |
| 5. `par_map` capture rule | `F: Sync` in `argot_std::par_map`, `!Sync` capabilities; rustc's error mapped in `cli.rs::map_rustc`; shared-state types by `check_ty` | `CONC001` threads, `CONC002` task mutates a capture, `CONC003` shared mutable state (`Arc`, `Mutex`, `Rc`, `RefCell`, atomics), `CONC004` task captures a non-`Sync` capability |
| 6. Invariant privacy | `Collector::check_inv_construct`, `visit_place` | `INV001` construction or field write (incl. `&mut` borrow of a field) outside the type's impls, `INV002` a method returns `&mut` |

Effect computation, in more detail:

- Closures are charged to the function that writes them (they cannot be
  returned or stored, so they cannot outlive it). A mentioned fn item counts as
  a call. A call through a function pointer adds every effect of the capability
  types in its arguments, and the trap kind `fnptr`. A function pointer may
  only be called directly or passed to a non-generic local function: as a
  generic argument of any std, `argot_std` or local generic item it is `STD001`.
- Generic functions are walked once per instantiation reachable from each root;
  what cannot be resolved at the root shows as `latent(T)`.
- Calls into std are trusted for their own behaviour, but std can call back
  into the program through trait impls. For every local type reachable from the
  type arguments of a std call (including closure signatures and associated
  types), the type's impls of std traits are walked. Exploits `e1`-`e4` cover this.
  Field types and associated types are normalised first (`Cx::norm`), so a type
  spelled `<Tag as Pick>::Out` is the type it names. The walk fails closed
  (`opaque`, which is `EFF900` / `NOTRAP003` / `SEC001`) on what trusted code
  could call unseen: a trait object, a `fmt::Arguments`, a projection that does
  not normalise; a function pointer is charged like an indirect call.
- A value coerced to a trait object is a use of every std-trait impl of its
  type (`Site::Unsize`). Only `derive(Debug)` can do this in a program (it hands
  each field to std as `&dyn Debug`); users cannot write `dyn`.

## Rules added after the adversarial review

The review found seven holes (all reproduced; repros are `tests/exploits/x*`).
Each was closed by a rule, not by matching the repro:

- **Every body is checked** (`run`). Constants, associated constants, inline
  `const { }` blocks and array-length constants go through the same `Collector`
  as functions; a body kind the pass does not know is `EFF900`. A use of a local
  constant is a `Site::Const`: whatever its body mentions is charged to the user,
  except traps (they are compile-time errors). A constant, of any kind, may not
  have a function-like type (`SUB010`). Constants of crates other than `core`
  and `alloc` are rejected (`std::env::consts::OS`).
- **`argot_std` functions can only be called directly** (`visit_const_operand`,
  `check_args`). Used as a value (`let m = Secret::map;`, `root as fn() -> Root`,
  passed to an `impl Fn`) they are `SEC001` / `SEC004` / `SEC002` / `CAP004`. The
  label checks and `CAP001` are attached to direct calls, so this is what makes
  them unavoidable.
- **`Secret::map` target tracing does not look through a local whose address is
  taken** (`Collector::trace`, `borrowed`): `*(&mut f) = other` cannot swap the
  function after it was vetted.
- **`Secret<T, P>: Clone` only for `T: Copy`**, implemented as a bitwise copy.
  `argot_std` no longer runs any user code on a plaintext except the vetted
  `map` target. Other secrets are duplicated with `s.map(named_fn)`.
- **Generic arguments are checked at every use** (`check_args`), for local
  callees too, and so are `type` aliases and associated types of impls
  (`structural_checks`). A function pointer may not be a generic argument of a
  local generic function or trait method, and function pointers may not be
  compared (`STD001`): generic code could format or compare them.
- **Trap labels re-audited** (`allow.rs`). Now `trap(arg)`: `Ord::clamp`,
  `f64::clamp`, `BTreeMap/BTreeSet::range`, `BTreeMap::extract_if`,
  `char::{to_digit, from_digit, is_digit}`, `from_str_radix`,
  `with_capacity` (Vec, String, VecDeque), `Vec::resize`, `vec![x; n]`,
  `str::repeat`, `slice::repeat`, `sort_by*` / `sort_unstable_by*` (std may
  panic on a comparator that is not a total order), `ExactSizeIterator::len`.
  Two conditional labels (`Cx::conditional_traps`): `trap(fmt)` on
  `format!` arguments and `to_string` when a hand-written `fmt` impl is
  reachable from the argument type (std panics if it returns `Err`), and
  `trap(ord)` on `sort`, `sort_unstable` and any std call over a
  `BTreeMap` / `BTreeSet` when a hand-written `Ord` / `PartialOrd` is reachable
  from the type arguments. Derived impls are not hand-written; fields are
  followed.
- **Effect summaries fail closed on cycles** (`Cx::summary`): a summary that is
  re-entered while being computed is `opaque`, which rejects the function with
  `EFF900`, instead of being cached with an empty effect set.
- **Lexical**: raw identifiers and raw lifetimes are removed (`SUB017`); an
  import may not rename a macro or import a non-allowlisted one (`STD002`);
  every definition (not only fn / struct / const) must come from an
  allowlisted expansion.

## Rules added after the second adversarial round

A second round found accepted programs that broke rules 1-4 and the
check/run integration (repros and variants are `tests/exploits/y19`-`y47`).
What changed, by root cause:

- **Function pointers handed to trusted generic code** (`Option::map(f)`,
  `Vec::retain`, `array::map`, `par_map`, `slice::sort`, `slice::contains`,
  `cmp::max`, `Result::unwrap`). std calls, compares or formats the pointer and
  nothing was charged. A function pointer (or a type containing one) is now
  `STD001` as a generic argument of *every* non-local item, not only trait
  methods; the exceptions are `Clone`, `From`/`Into` and the `Fn` traits. As a
  second line, `Cx::active_tys` charges a function-pointer type argument like
  an indirect call (`fnptr` trap, effects of the capabilities in its inputs),
  so a `#[no_trap]` function or a `Secret::map` target that reaches one is
  rejected by rule 2 / rule 4 as well. `y23`, `y24`, `y31`-`y34`, `y40`, `y41`.
- **`derive(Debug)` erased its fields** to `&dyn Debug`: a hand-written `Debug`
  of a field ran with no effect charged. Now `Site::Unsize`. `y19`.
- **Projections were not normalised** in field types (`caps_in_ty`,
  `manual_reach`) and in associated types of impls (`active_tys`), which hid
  capabilities from the fn-pointer rule, hand-written `fmt` / `Ord` impls from
  `trap(fmt)` / `trap(ord)`, and user impls from the std-callback walk.
  `y20`, `y25`, `y43`, `y44`.
- **`fn main` must return `()`** (`AMB001`). Any other return type goes through
  std's `Termination`, which prints the error to ambient stderr, sets the exit
  status and runs the error's `Debug` impl after `main` has returned. `y21`, `y22`.
  (Since the Stage 0 conformance work `argot_std::Status` is the one other
  return type; see below.)
- **`fmt::Arguments` is a type-erased bundle of fmt impls.** It may appear only
  inside the expansion of an allowlisted std macro (`STD001` in a signature or
  a local, or as a generic argument of a local function, which is where
  `write!(x, ..)` delivers it when `x.write_fmt` is a user method). `y26`.
- **A `Formatter` hides its sink.** `Formatter::write_str` is labelled pure, so
  every sink a program can put behind a `Formatter` must be pure: the methods
  of a user `impl fmt::Write` must have no effect, no trap and nothing latent
  (`EFF001`). `y27`.
- **`root()` only in the body of `main`** (`CAP001` in a closure written in
  `main`): such a closure could be a `par_map` task. `y28`.
- **Unique agent-facing names.** Two definitions with the same path-based name
  (`fn helper` in two blocks, a method in `impl W<A>` and `impl W<B>`, two
  `impl From<_> for X`) made `view` and `query` join records by a non-unique
  key. The second and later definitions, in source order, are now named
  `name#2`, `name#3` in every record (`DEF`, `FN`, diagnostics, `put`). `y29`.
- **`argot-rs test` checks what it builds** (see Commands). `y30`, `y45`-`y47`.
- **Trap labels that depend on the implementor** (`Cx::iterator_traps`). The
  allowlist labels a trait method once; these implementors panic inside std:
  any `core::iter` call over a `RangeFrom` (or an adaptor holding one) is
  `trap(overflow)` (`Step::forward`); `Iterator::count` is `trap(overflow)`
  unless the receiver is a memory-backed std iterator or a small-integer range
  behind adaptors that neither concatenate nor repeat (`Cx::finite_iter`;
  `Range<u128>`, `RangeInclusive<usize>`, `Chain`, `Flatten`, user iterators
  are not); `count` / `last` over `iter::repeat` are `trap(panic)`;
  `nth` / `nth_back` / `skip` / `step_by` over an `Enumerate` are
  `trap(overflow)`. A program may not implement `ExactSizeIterator`
  (`STD001`): std's adaptors assert its `len` contract where no label can see
  it. `y35`-`y39`, `y42`.
- A false reject found on the way: `assert_eq!` / `assert_ne!` were on the
  macro allowlist but always rejected (`core::panicking::AssertKind`, the enum
  their expansion passes to `assert_failed`, was not an allowed type). It is
  now allowed inside those expansions; test code needs it.

## Rules added after the third adversarial round

Four accepted programs broke determinism or the removed-features guarantee
(repros and variants are `tests/exploits/w01`-`w04`). By root cause:

- **The lexical pass did not read the text rustc lexes.** rustc strips a
  shebang line from the crate root file; the lexical pass tokenised it, and a
  `"` on that line opened a "string" that hid everything up to the next quote:
  `unsafe impl Sync` (a write capability inside a `par_map` task), forbidden
  attributes, written lifetimes, `mod name;`. The same holds for a byte order
  mark and for a frontmatter block (`---`, with `#![feature(frontmatter)]`
  hidden in the same way). Closed in three layers:
  1. `lex::file_tokens` applies rustc's preprocessing (BOM, `strip_shebang`,
     frontmatter-aware tokenising) and rejects each of the three with `SUB018`;
     the remaining checks then run on the real token stream.
  2. Tripwire, `LEX001`: the typed pass looks up the start of every definition
     rustc reports in the set of token starts the lexical pass computed. A
     definition where the lexer saw no token means the two read different
     programs, whatever the cause.
  3. The lexer-only facts that matter most are read again from the typed
     program: `unsafe fn`, `unsafe impl`, `unsafe trait` are `SUB001` in
     `structural_checks` (hand-written ones; `derive(Clone)` expands to an
     `unsafe impl TrivialClone`).
  `w03`, `w03b`-`w03d`. (`x10` / `x11` were shebang attacks too; they were
  rejected by accident, as a library without `main`, not for what they hid.)
- **Files the checker never read were built.** `mod name;` / `#[path]` make
  rustc compile a sibling file that the lexical pass never opens. The lexical
  `SUB016` / `SUB014` still fire on the declaration; in addition `typed::run`
  walks rustc's source map and rejects (`SUB016`) any source file of the local
  crate that is not the crate root file (`include!`, `include_str!` and
  `include_bytes!` targets too). The only exception is the pseudo-file that
  holds the re-parsed output of a proc macro (`argot_macros`). Byte offsets
  (`byte_range`) are taken in the root file only. `w04`.
- **`argot-rs test` ran tests on parallel threads** sharing stdin. Now one at a
  time, in name order (see Commands). `w01`.
- **`par_map` traps were schedule-dependent.** Every worker that trapped
  printed its own panic message, and under `-C panic=abort` the first to
  return from the panic hook ended the process, so the set and order of
  messages varied. `argot_std` now installs a panic hook (first `par_map`
  call) under which a trapping worker records its trap and waits. The parent
  takes the first chunk in input order that trapped, after every earlier chunk
  has finished (a chunk runs its items in order, so this is the trap of the
  lowest failing index, the one a sequential `map` hits), prints one record
  (`thread 'par_map' panicked at <file:line:col>:` and the message, no thread
  id) and only then lets that worker go on to abort (or, in a test build,
  unwind; the parent re-raises the payload). A nested `par_map` reports its
  trap to the enclosing call instead of printing, so the rule holds at every
  level. If an earlier chunk does not terminate, neither does the call, as
  with a sequential `map`. `w02`, `w02b`, `w02c`, and two unit tests in
  `argot_std`.

## Added for the Stage 0 conformance specs

Five conformance specs (c25, c37-c40) needed an exit status, raw stdin, standard
error and real files. All four are capabilities reached from `Root`; nothing
ambient was allowlisted.

### API

| Item | Effect | Notes |
|---|---|---|
| `Root.exit: Exit` | | the exit-status capability, `!Sync` |
| `Exit::ok(&self) -> Status`, `Exit::fail(&self) -> Status` | `proc.exit` | status 0, status 1 |
| `Exit::code(&self, u8) -> Option<Status>` | `proc.exit` | `None` for a reserved status |
| `Exit::is_reserved(u8) -> bool` | pure | 3, 101, 126-255 |
| `Status` | | what `fn main() -> Status` returns; no constructor, no accessor, not `Clone` / `Send` / `Sync` |
| `Console::read_line_raw(&self) -> Option<String>` | `console.read` | one line with its terminator; `None` at end of input, on an error, or if the line is not UTF-8 |
| `Console::read_bytes(&self) -> Vec<u8>` | `console.read` | the rest of stdin, unchanged |
| `Console::print(&self, &str)` | `console.write` | no newline added (c39 prints a file's contents as they are) |
| `Console::eprintln(&self, &str)` | `console.err` | standard error; a failed write is ignored |
| `Root.dir: Dir` | `fs.read`, `fs.write` (unchanged) | now the real working directory |
| `Root::mem_dir(&self) -> Dir` | `root.mint` | a fresh in-memory directory |
| `IoError::Denied(String)` | | a name the capability does not reach |

Raw stdin returns plain `String` / `Vec<u8>`, not `Untrusted`, because
`read_line` does; wrap with `Untrusted::new` to force a `#[parser]`.

### Exit status: `fn main() -> Status`

The exit status is a value, not an action. `Exit` mints a `Status`; a `Status`
does nothing until it is the value `main` returns; `argot_std`'s `Termination`
impl then hands the number to the runtime. There is no `exit()` call anywhere.

- **Nothing is skipped.** Minting a `Status` never diverts control: the rest of
  the function, every caller up to `main`, and every drop run as written. "Stop
  now" is an ordinary `return` in `main` (`v18`). A trap after a status was
  chosen is still a trap, exit 134 (`v17`).
- **Only from `Root`, only in `main`.** `Exit` has a private field (`CAP002` to
  forge it or a `Status`: `v05`, `v05b`), and `root()` is `CAP001` outside
  `main`. `main` may return `()` or exactly `argot_std::Status`;
  `Result<Status, E>`, `Option<..>`, or a local type with its own `Termination`
  impl are `AMB001` (`v06`, `v06b`). In the test configuration `main` is not the
  entry point and a `#[test]` function must return `()` (`AMB001`, `v23`), so a
  `Status` has no effect there at all. `main` is the function written as
  `fn main` at the top level of the file: nothing may be imported as `main` and
  nothing else may be named `main` (`CAP003`, `v21`).
- **An effect.** `ok`, `fail` and `code` carry `proc.exit`, so every function
  that can influence the exit status shows it, through generics, function
  pointers and closures like any other effect (`v11`); `Exit::code` as a value
  is `CAP004` (`v07`). A `Secret::map` target (`SEC001`, `v04`) or an
  `Untrusted::parse` target (`SEC004`) must be effect-free, so it cannot mint
  one.
- **Not in tasks.** `Exit` is `!Sync` and `Status` is neither `Sync` nor
  `Send`: a `par_map` task cannot capture, receive or return either
  (`CONC004`; `v01`, `v01b`, `v01c`).
- **Not in `#[no_trap]` / `#[parser]` code**: `NOTRAP004` if such a function
  reaches `proc.exit`, directly or through callees and closures (`v02`, `v02b`,
  `v03`, `v19`; through a function pointer it is `NOTRAP003`, `v02c`). With an
  inert `Status` this is not needed for soundness; it keeps "how the program
  ends" out of the code whose contract is about not ending it.
- **Reserved statuses.** `Exit::code` returns `None` for 3 (`argot-rs run`
  refused), 101 (a trap in a build that unwinds), 126 / 127 (shell: cannot run)
  and 128-255 (signals; 134 is the trap status), so none of them can be
  produced without the event it stands for (`v16`). `None`, not a trap:
  trapping on 134 would produce 134.

### Standard error and raw stdin

`Console` already bundled stdin and stdout, so stderr and the raw reads are
methods on it rather than new capability types (no finer attenuation than
before). `eprintln` has its own label, `console.err`, so "writes diagnostics"
and "writes output" are told apart in effect sets. `Console` is `!Sync`: no
task can write stderr or race for stdin (`v09`, `v09b`). `eprintln!` and
`std::io` stay rejected (`v10`, `v10b`).

`read_line`, `read_line_raw` and `read_bytes` share std's one stdin buffer, so
they can be mixed.

### The real directory

`root().dir` is the process's working directory at the time of the `root()`
call, canonicalised once. A name is a relative path of plain components
separated by `/`. Refused with `IoError::Denied`, before the file system is
touched: a leading `/`, a `.` or `..` component, an empty component (`a//b`,
`a/`), a backslash, a NUL, anything the platform parses as more than one plain
component. The empty name is `NotFound`. Then, for the real backend:

- the name is resolved one component at a time, starting at the root, and
  only entries inside the root are ever examined. A symbolic link is read, not
  followed by the OS, and its target is resolved the same way. The operation
  is refused with `Denied` at the first link whose target leaves the root,
  judged by the text of the link alone: a `..` that steps above the root, or
  an absolute target that does not spell a path under the (canonical) root.
  What is behind such a link is never looked at, so `Denied` is the outcome
  whether the target exists, does not exist or is unreadable: the error is not
  an oracle for the file system outside the root (`v20`). `NotFound` and
  `Other` are always about an entry inside the root;
- `read_to_string` resolves the whole name and reads that path;
- `write` follows a symbolic link in the last component only if it resolves,
  inside the root, to an existing entry; a dangling link is refused. It
  creates or replaces a file and never creates directories;
- `remove` removes the entry itself and never follows a link in the last
  component;
- `list` returns the UTF-8 names of the regular files directly in the root
  that `read_to_string` would reach, sorted by bytes; sub-directories and
  links that leave the root are not listed. The order does not depend on the
  file system.

`DirRead` (from `read_only()`) holds the same root and the same rules with the
write methods absent, and stays `Sync`. `v13`, `v14` (16 traversal names x 4
operations), `v15` (symlinks), `v20` (24 names through links that leave the
root), and four unit tests in `argot_std`.

**Backends cannot be used to dodge effects.** The backend is a private enum
inside `Dir`; a program can only get the real directory (`root().dir`) or a
fresh in-memory one (`Root::mem_dir()`, which needs `&Root`, so `main` or a
function `main` handed the whole root to). Both are the type `Dir`: the effect
labels are on the methods, the type is `!Sync`, and the name rule is the same,
whichever backend is behind it (`v12`, `v12b`, `v12c`, `v05c`). The in-memory
directory exists for hermetic tests and examples (`e2_wordcount` uses it) and
for the Stage 0 corpus printer, whose programs run concurrently in one working
directory.

## Rules added after the fourth adversarial round

Five accepted programs broke guarantees of the Stage 0 additions (repros and
variants are `tests/exploits/v20`-`v24`). By root cause:

- **The entry point was found by spelling.** The CLI checks a file as a
  program if it has `fn main` at the top level and as a library otherwise, but
  rustc resolves the name `main` in the crate root, through imports:
  `use start as main;`, `use m::main;`, `use m::*;`. Such a program was checked
  as a library (no `main`, so no `AMB001` on its return type) and then built
  and run as a program whose entry point returned a `Result`. Now: an import
  may not bring anything into scope as `main`; no function, constant, static
  or constructor other than the crate-root `fn main` may be named `main`
  (which closes glob imports: there is nothing for them to find); the entry
  point rustc reports must be that function; and `run` refuses (exit 3,
  nothing built) a file with no `fn main` at the top level. All `CAP003`.
  `v21`, `v21b`-`v21d`.
- **`#[test]` functions were entry points with only one of `main`'s rules.**
  They may call `root()`, but nothing stopped the program from calling one, so
  `par_map(&xs, |_| a_test())` gave every task its own `Root` (stdin races,
  stderr in schedule order, every write capability in a task). A `#[test]`
  function may now not be called or used as a value (`CAP003`), exactly like
  `main`. `v22`, `v22b`.
- **The return type of a `#[test]` function was not checked.** libtest calls
  `Termination::report` on it: a `Status` decided the outcome of the test and
  the exit status of the run, and a `Result` had its error formatted and
  printed after the function returned. A `#[test]` function must return `()`
  (`AMB001`). `v23`, `v23b`.
- **Directory errors told what exists outside the root.** The path was handed
  to `canonicalize` before the containment check, and the OS error became
  `NotFound` / `Other`, so through a link that leaves the working directory
  the three error variants answered "does this path exist" for any path on the
  machine. Resolution is now component by component inside the root and stops
  with `Denied` at the link that leaves it (see "The real directory"). One
  pinned behaviour changed with it: reading a dangling link that points
  outside the root is `Denied`, not `NotFound`. `v20` and the unit test
  `real_dir_is_no_existence_oracle`.
- **`Console::print` output could be lost.** std holds the text after the last
  newline in a line buffer, and a trap aborts without flushing it. `print` now
  flushes, so what a returned `print` call wrote is on stdout whatever happens
  next. `v24`.

## Trusted base

`rustc` (type checking, borrowck, `Sync`, privacy); `checker/` (in particular the
effect labels in `allow.rs`: a wrong label is a soundness bug); `argot_std`
(no `unsafe`, but it is the one crate allowed `Arc`, `Mutex`, `Cell` and threads);
`argot_macros`; std itself.

## Stubbed, missing or known-weak

- **Fixed during integration:** `check` did not run rustc's MIR lints (rustc
  runs them only when it generates code), so a program with a constant overflow
  or a constant out-of-range index passed `check` and then failed to build.
  `check` now asks for them and reports `LINT001`
  (`tests/exploits/z01_*.rs`, `z02_*.rs`). `run` still refuses with `BUILD001`
  if a build fails for any other reason after an accepted check.
- **Fixed during integration:** every indexed read or write through a slice
  reference (`a[i]` with `a: &mut [i32]`) was rejected with `SUB003`, because
  rustc lowers the bounds check to a compiler-made fake raw pointer
  (`RawPtrKind::FakeForPtrMetadata`). That rvalue and the temporary that holds
  it are now exempt; user-written raw pointers are still rejected
  (`tests/accept/ok14_slice_index_write.rs`).

- **Contracts are recorded, not checked.** `#[requires]`, `#[ensures]`,
  `#[invariant]` expressions and `#[law]` are shown in views but never executed:
  no property testing, no counterexamples, no SMT. The invariant obligation "at
  every exit" is therefore not enforced; only invariant *privacy* is. The examples
  test their laws with ordinary `#[test]` functions.
- **No `fix` command and no `apply:` lines.** Diagnostics carry a `hint:` text,
  not a template edit. No oscillation detection.
- **`view`** implements `--sigs [--prefix]` only (no `--deps`, `--coverage`, no
  per-prefix count summary). **`query`** implements `effects`, `flows`, `parsers`
  (no `callers`, `wiring`). Views and queries require a program that passes `check`.
- **No definition store.** Source is one `.rs` file per crate (`mod name;` is
  `SUB016`). `put` rewrites the definition's byte range in that file, guarded by
  the content hash, and does not roll back if the new text fails the check.
- **Single crate.** The only dependency a checked program can use is `argot_std`.
- **`Net`, `Clock` and `Table` are mocks**; no WASM build; no canonical formatter.
- **Directory confinement is check-then-use.** std has no `openat`, so a path
  is canonicalised and checked, and then opened by name. Another process that
  swaps a directory for a symbolic link between the two steps can redirect the
  operation. A hard link inside the root to a file outside it is not
  detectable and is followed. Special files inside the root (FIFOs, devices)
  are opened like any file and can block.
- **Links are judged by their text, conservatively.** An absolute link target
  is accepted only if it spells a path under the canonical root. One that
  reaches the root through another link outside it (`/tmp/work/a` where `/tmp`
  is a link to `/private/tmp`), or that differs from the root only in letter
  case on a case-insensitive file system, is `Denied` although it resolves
  inside: deciding otherwise would mean examining paths outside the root. More
  than 40 links in one resolution is `IoError::Other`. What a program can still
  learn about the outside is the text of the links inside its directory
  (through `Denied`), which is content of the directory itself.
- **The directory API is small.** No sub-directory narrowing (`dir.sub("x")`),
  no directory creation, no listing of a sub-directory, no metadata, text only
  (`read_to_string` on a non-UTF-8 file is `IoError::Other`), whole-file reads
  and writes. `list` cannot report an error (it returns what it could read).
  The root is the working directory at the `root()` call; a second `root()`
  gives a second capability to the same directory.
- **Writes to stdout can trap unlabelled.** `Console::println` / `print` use
  std's `println!` / `print!`, which panic if stdout is closed or the pipe is
  broken; `print` also panics if its flush fails. This predates the Stage 0
  additions and is not in any trap set. `eprintln` ignores a failed write
  instead. `print` flushes on every call (one system call each); `println`
  relies on std's line buffer, which writes a line out when it is complete.
- **`Exit::code(n)` for a reserved `n` is a run-time `None`**, not a check-time
  error, also when `n` is a literal.
- **`Console` is one capability** for stdin, stdout and stderr: a function that
  should only log to stderr still receives the right to read stdin. The effect
  set tells them apart; the type does not.
- **`#[no_trap]` is syntactic and coarse.** `n / 2` is rejected (use
  `checked_div`), as is any indexing, even when obviously in range.
- **Resource exhaustion** (memory, stack) is not a tracked trap; `view` prints a
  note. Non-termination is not tracked. Explicit size requests (`with_capacity`,
  `vec![x; n]`, `resize`, `repeat`) are tracked as `trap(arg)`. Not tracked:
  "capacity overflow" panics reached by *growing* a collection past
  `isize::MAX` bytes, which includes `collect()` from an iterator with a huge
  `size_hint` (`(0..n).collect::<Vec<u64>>()` for n near 2^60) and collections
  of zero-sized elements. A `Secret::map` target can therefore still abort
  depending on the secret by requesting memory, the allocation channel the
  design puts out of scope.
- **Cyclic effect summaries are rejected, not solved.** Impl methods that the
  walk cannot instantiate exactly (impls not of the shape `impl<P..> Tr for
  Adt<P..>`, or methods with their own generics) are summarised once; if such
  summaries reach each other the functions are rejected with `EFF900` (no
  fixpoint is computed). Exploit `x08`.
- **Conservative false rejects introduced by the review fixes**: `sort_by` and
  friends, `vec![x; n]`, `with_capacity`, `clamp` and `to_digit` are rejected in
  `#[no_trap]` / `Secret::map` code; a hand-written `Ord` or `fmt` impl makes
  `sort`, BTree operations and `format!` over that type `trap(ord)` / `trap(fmt)`
  even when the impl is correct; a function pointer cannot be passed to a
  generic function; `argot_std` methods cannot be passed by name
  (`.map(Dir::list)`); `Secret<String, P>` is not `Clone`.
- **`latent(T)` is noisy**: any std call that mentions `T` (`Vec<T>::push`)
  marks it, because the checker does not read std's trait bounds.
- **The allowlist is a hand-written table** checked only by the tests here.
  Expect false rejects (`STD001`) for reasonable std methods that were not
  listed; float formatting and many iterator adaptors are covered, `Cow`, `char`
  conversions and numeric parsing only partly.
- **rustc error mapping is by message text** (`CONC002`, `CONC004`, `SEC001`-`SEC005`,
  `CAP002` when rustc itself rejects the program). The program is rejected either
  way; a wording change in rustc would degrade the *code*, not the verdict.
- **Trap records of the main thread are not byte-identical across runs.** A
  trap outside `par_map` is printed by std's default panic hook, which
  includes the OS thread id (`thread 'main' (12345) panicked at ...`). The
  message, the location and the exit status (134) are deterministic. Traps
  inside `par_map` are printed by `argot_std` without an id.
- **A byte order mark, a shebang line and a frontmatter block are rejected**
  (`SUB018`), also where they would be harmless. Files with `\r\n` line
  endings are accepted (rustc normalises them without changing token
  boundaries).
- **`LEX001` and the typed `unsafe` re-check have no test of their own**: with
  the preprocessing mirrored there is no known input on which the lexical pass
  and rustc disagree. They are there for the next such input.
- **Timing, termination and allocation channels** for secrets are out of scope,
  as in the design.
- **`check` and `run` do not look at test code.** `#[cfg(test)]` items and
  `#[test]` functions are not in the program they analyse and build. Only
  `argot-rs test` builds them, and it checks that configuration first. Running
  the tests any other way (`cargo test`, as this repo does for the examples)
  runs unchecked code.
- **Implementor-dependent trap labels are a hand audit** of `core::iter` in the
  pinned nightly (`rustc_inherit_overflow_checks`, `expect`, `panic!` sites).
  Overflows that need more than `usize::MAX` iterations (`Enumerate::next`
  over an endless iterator, the default `count` / `position`) are treated as
  non-termination and not labelled. Another std version, or an implementor
  that was missed, is a soundness bug of the same kind as a wrong allowlist
  label.
- **Conservative false rejects introduced by the second round**: a function
  pointer cannot be passed to any std or `argot_std` function (wrap the call in
  a closure: `opt.map(|x| f(x))`), nor stored in an `Option` / `Vec` that is
  then used through methods; `.count()` on ranges of wide integers, `chain`,
  `flatten` and user iterators, `for i in 0..` and `.zip(0..)`, and
  `.enumerate().skip(n)` are rejected in `#[no_trap]` / `Secret::map` code;
  `ExactSizeIterator` cannot be implemented; a `fmt::Write` sink cannot hold a
  capability (collect into a `String`, then print it); `main` cannot return a
  `Result`; a helper function in a test module cannot call `root()` (mint it
  in the `#[test]` function and pass `&Root`).
- **Conservative false rejects introduced by the fourth round**: a `#[test]`
  function cannot return a `Result` (no `?` at the top of a test; assert on
  the result) and cannot be called by another test; no function, constant or
  type constructor in any module may be named `main`, and `use ... as main` /
  `use m::main` are rejected also where they would be harmless.
- The typed pass has no soundness proof. It was attacked only with the programs
  in `tests/exploits/`, and one adversarial review already found seven holes in
  it; assume there are more.

## Departures from the design

- **Trap-freedom of callees is computed, not annotated.** A `#[no_trap]` function
  may call any function whose computed trap set is empty; the callee need not be
  marked. Same for the function passed to `Secret::map`.
- **`Secret::map` and `Untrusted::parse` need a named function**, not merely a
  non-capturing closure, so that the audit listing has a name.
- **Hashes are 8 hex digits**, not 4, since they guard `put`.
- **`panic = "abort"` is not set**: the driver links `rustc`, which needs unwinding,
  and a cargo profile is workspace-wide. Unwinding is not observable from Argot
  code (`catch_unwind` is not allowlisted). `overflow-checks` is on in every profile.
- **`Console::read_line`** (effect `console.read`) was added during integration:
  without it a program had no input channel at all (`std::io` is `AMB001`).
- **Extra capabilities**: `Console` (stdin, stdout, stderr are ambient
  otherwise), `Exit` / `Status` (the design has no exit status), and
  `Root::table` / `Root::declass` / `Root::mem_dir` as the minting points for
  `Table`, `Declass<P>` and an in-memory `Dir`.
- **`main` may return `Status`**, the one exception to "`main` returns `()`".
- **`TableRead` is made by `Table::into_read(self)`** (a frozen snapshot), so
  `get` can return `&V`.
- **E2 needs one type annotation** (`let mut m: BTreeMap<String, u64>`); the
  design's listing does not compile as written (`saturating_add` on an integer of
  unknown type).
- **User traits are allowed** (the design's grammar lists only struct / enum / fn /
  const, but its own S2 discussion uses `T: Sink`).
- **Derives** may construct an invariant-carrying type (they are impls of that type).
- `'static` is rejected like any other written lifetime.
- `STD002` (macro), `AMB001`, `DET001`, `CAP00x`, `EFF900`, `INV002`, `LEX001`, `NOTRAP004` and the
  `SUB0xx` family are codes this prototype introduces; the design names only
  `STD001`, `SEC001/2`, `CONC003/4` and `INV001`.
