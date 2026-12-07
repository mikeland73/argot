# argot-graph: P3 Phase 0

The graph query/patch protocol of `docs/designs/graph-source.md`, built over a plain Rust cargo
workspace with no new language semantics. It exists to test one bet cheaply: does a fact-carrying
definition graph behind a query/patch protocol lower context tokens per edit and repair loops,
compared with text files that have the same fact queries?

Nothing here measures that yet. This directory is the tool, a fixture and tests; the experiment
harness is separate.

## Layout

```
Cargo.toml            binary crate "argot-graph" (stable Rust)
SPEC.md               the only documentation an agent gets (about 1,770 tokens at bytes/4)
src/main.rs           CLI, record stream, patch block framing
src/parse.rs          tree-sitter extraction per file: definitions, hashes, raw references
src/index.rs          workspace scan, per-file cache, cross-file name resolution
src/query.rs          q index / specs / card / slice / facts / grep
src/patch.rs          set / del / rename / read, dryrun, commit, fact delta, q check
src/check.rs          shadow copy, cargo check, diagnostic translation, state directory
src/util.rs           hashes and guards, budgeted output, bracket-balanced framing
tests/protocol.rs     27 end-to-end tests on temporary copies of the fixture (12 are review regressions)
fixtures/inventory-service/   hand-written cargo workspace: 8 modules plus a bin, 70 non-test functions and methods, 20 tests
```

## Build, test, run (from the repository root)

```
devbox run -- cargo build --release --manifest-path prototypes/graph-protocol/Cargo.toml
devbox run -- cargo test --manifest-path prototypes/graph-protocol/Cargo.toml
devbox run -- cargo test --manifest-path prototypes/graph-protocol/fixtures/inventory-service/Cargo.toml

BIN=prototypes/graph-protocol/target/release/argot-graph
WS=prototypes/graph-protocol/fixtures/inventory-service
$BIN --ws $WS q index
$BIN --ws $WS q slice pricing.order_total depth 2 budget 3000
devbox run -- $BIN --ws /path/to/a/copy dryrun < patch.txt     # patch, dryrun and q check need cargo
```

Read-only queries need no toolchain. `patch`, `dryrun` and `q check` run
`<cargo> check --all-targets --message-format=json`.

| Setting | Meaning |
|---|---|
| `--ws DIR` / `ARGOT_WS` | target workspace (default: current directory) |
| `ARGOT_CARGO` | cargo command, split on whitespace (default `cargo`), e.g. `ARGOT_CARGO="sh /path/wrapper.sh"` |
| `--state DIR` / `ARGOT_STATE_DIR` | index cache, shadow copy, diagnostics cache, checkpoint, lock. Default: `$TMPDIR/argot-graph/<hash of workspace path>` |
| `--read-only` / `ARGOT_READONLY=1` | files arm: patches are refused, records carry `file:line` |
| `--allow-broken` (or `patch --allow-broken`) | apply a patch even when cargo check fails |
| `ARGOT_VERBOSE=1` | print `note index refreshed <files>` on stderr |

## The three arms

| Arm | Agent gets | Invocation |
|---|---|---|
| (a) graph protocol | `SPEC.md`, the `argot-graph` tool, **no file tools** | `argot-graph --ws WS <record>` or records on stdin. Run it where `cargo` resolves (inside `devbox run --`, or set `ARGOT_CARGO`). |
| (b) plain files | ordinary read/edit/grep tools and `cargo check` | no argot-graph at all |
| (b') files plus q | ordinary file tools, plus read-only queries and fact deltas | `argot-graph --ws WS --read-only q ...`. Give the agent `SPEC.md` without its "Patches" section. |

In (b') every query re-reads the files, so edits made behind the tool's back are picked up on the
next query (content-hashed; no mtime trust). Records carry `src/file.rs:start-end` so the agent
can go from a fact to an edit. The fact delta in (b') is `q check`: it runs cargo check on the
current files and reports interfaces changed, definitions added or removed, body changes,
dependents and all diagnostics, relative to a checkpoint. The checkpoint is the state at first
contact (run any query at task start), or the last `checkpoint` record. Guards are shown in (b')
but nothing enforces them, which is the point of the comparison.

In (a) records carry no file names. `q check` is available there too.

## Design decisions

**tree-sitter, not syn.** (1) It recovers from syntax errors, and in arm (b') the files are
routinely broken mid-edit; syn gives nothing for a file that does not parse. (2) Every node has
an exact byte range, which is what `set`, `rename` and diagnostic mapping need; syn needs
`proc-macro2` span tricks for that. (3) Comments and doc comments stay in the tree, so a
definition's text round-trips. (4) The design names tree-sitter for Phase 0. The cost is that
macro bodies are token soup; calls inside `assert_eq!`, `format!` and friends are recovered by a
token scan (including `{NAME}` inline format arguments), which is cruder than the rest.

**Files stay the source of truth.** There is no store. Every command reads the workspace,
hashes each file and re-parses only files whose hash changed (`index.json` in the state
directory). Cross-file resolution is recomputed each time. On the fixture a warm query takes
about 7 ms and a cold one about 0.17 s (measured once on this machine, release build).

**State lives outside the workspace** so arms (b) and (b') do not see shadow copies or caches in
their greps.

**Hashes.** Body hash: SHA-256 over the leaf tokens of the definition, including attached doc
comments and attributes, so it ignores whitespace and nothing else. Interface hash: the tokens
of the signature only (fn: all but the body block; const/static: all but the value; struct,
enum, type: everything; trait and impl: header plus member signatures). Guards are the first 20
bits in base32. Twenty bits means a stale edit slips through one time in a million; fine for an
experiment, not for a product.

**Check before write.** A patch is applied to an in-memory copy, written to a shadow directory
and checked there. The real files are written only after the check passes (or
`--allow-broken`), so "rollback" is simply not writing. A failed write of one file restores the
files already written. A lock file serialises argot-graph processes per state directory.

**Write skew.** Per-definition guards do not protect a patch whose target is unchanged but
whose dependency changed. So: the read set (interface hashes of everything the patch's targets
reference, before and after) is recorded when the patch is applied; after cargo check the
workspace is read again; if anything changed, the read set is validated and the patch is
re-applied and re-checked on the new state (up to three times), or rejected with `P412`. A patch
disjoint from the concurrent change still commits.

Across invocations the read set is recorded per **session** (`--session ID` / `ARGOT_SESSION`,
default `default`) in the state directory: every definition whose signature or text a query
showed (index, specs, card, slice, grep hit) is stored with its interface hash. A patch is
rejected with `P412` when a dependency of its targets has a different interface than the one
the session was last shown. A session's own commits do **not** refresh its read set, so after
changing an interface the agent must re-read it or assert it with `read D @iface-guard` (the
guard is printed on the `delta interface ... changed iface @xxxx` line). That is deliberate:
it costs one card after an interface change and closes the case of a patch prepared before the
change. A dependency the session never read is not checked (it has no stale view of it).

**Budgets.** Tokens are bytes/4. Records are ordered by priority and emitted as a prefix; the
`truncated` marker is counted inside the budget. Only the record a query exists to show (the
slice target, a card) is ever cut, at a line boundary, with its own marker.

**Diagnostics** are rustc's, re-addressed: the primary span is mapped to the innermost
definition and to the top-level statement of its body. rustc codes are kept as the stable code;
the slug is a fixed table.

## Limitations

- **Names are not metadata.** Renaming a type changes the interface hash of every definition
  that mentions it, so a rename reports many `delta interface` lines (capped at 12 with a marker).
- **`delta dependents N rechecked`** counts definitions that reference a changed interface.
  cargo actually rechecks whole crates; there is no per-definition incremental check and no
  50 ms latency claim. A commit costs two cargo checks unless the baseline is cached.
- **A patch passes on `cargo check`, not on tests.**
- `set @new` cannot create modules, files, or members of trait impls. `rename` cannot move
  between namespaces or rename trait methods and trait-impl members.
- **`rename` needs an unused name.** The new identifier must not occur as a token anywhere in
  the workspace (for methods: not after `.` or `::`, and not as another method's name). This is
  a token check, not a scope check, so it refuses many harmless renames. It exists because
  renaming onto a name that is bound locally, imported by a glob or provided by std compiles
  and silently rebinds calls. Not covered: names produced by macro expansion (`macro_rules!`
  bodies are not analysed; only `write_fmt`/`write_str` are special-cased), and a method name
  that a trait implemented for the type provides but that nothing in the workspace calls yet.
- **`rename` rewrites only exact references** and is refused while any file has a syntax error.
  `likely`, `or-local` and `or-glob` sites are listed as `warn R010` and left alone; if one was a
  real reference and the old name still resolves to something else there, the compiler will
  not object. The warning is the only signal in that case.
- **Read sets are per session and only cover what queries showed.** Two agents that share a
  session id are one reader: a re-read by either hides the other's stale view. A session that
  inferred a signature from a call site inside another definition's text, without ever being
  shown the callee, is not protected.
- **Parse errors** are detected by tree-sitter, which may flag valid syntax it does not know;
  that produces a spurious `warn parse-error` and blocks `rename` for that workspace.
- Budgets below 40 tokens are treated as 40.
- Multi-line string literals are kept byte for byte by `set` and by queries, so their
  continuation lines are shown at their real column, not dedented with the code around them.
- The shadow copy holds the whole workspace; path dependencies that point outside it will not
  resolve there.
- Diagnostic caching is keyed on `.rs` and `Cargo.toml` content only.
- A killed process can leave a lock file; it is treated as stale after 10 minutes.
- Duplicate names (two `impl From<..> for T`, cfg-gated twins) get `#2`, `#3` in source order,
  which is not stable under reordering.
- `q log`, `move`, `addparam`, `retype`, `export`/`import`, `q help CODE` from the design are not built.
- Multi-crate workspaces (names get a crate prefix) were smoke-tested by hand once, not by the test suite.

## How name resolution can be wrong

Resolution is syntactic and best-effort. It is exact where Rust's own rules are simple and
honest where they are not, but it is not rustc.

- **Modules come from file paths**, not `mod` declarations: `#[path]`, `include!` and
  `cfg`-gated alternatives are not understood. `cfg` is ignored everywhere.
- **Paths** (`crate::a::b`, `super::x`, imported names, `Type::method`, glob imports,
  re-exports through `use`) are followed and reported as resolved. Wrong when a local item or
  generic parameter shadows an imported name, when a macro defines items, or with
  `<T as Trait>::f` (skipped).
- **Local variables** are recognised per function, not per scope. From the point where a local
  (let, parameter, closure parameter, loop or match binding) or a nested item named like a
  workspace definition can first be in effect, every use of that name in the function is
  reported as `ambiguous ... or-local` rather than resolved; uses before that point resolve
  normally. Bindings made inside macro arguments are not seen; patterns that bind an
  upper-case name are taken for constants.
- **Block-scoped `use`** declarations apply to the block they are written in. A named import
  resolves exactly; a glob import makes a name `or-glob` when the glob could provide it or its
  target is not a workspace module.
- **Method calls** have no type inference. The receiver type is known only for `self`,
  `self.field` (declared field type), parameters and `let` with a type annotation, struct
  literals, and `let x = Type::f(..)` when `f` is declared to return `Self` or `Type`.
  Otherwise the call is matched by method name alone: one candidate is `likely`, several are
  `ambiguous`, and a single candidate whose name is common in std (`len`, `get`, `new`, ...) is
  `ambiguous ... or-external`. Calls through chained expressions, closures, iterator items
  and trait objects all land here. A receiver whose declared type is not a workspace type
  (`Vec<Order>`, `String`) is dropped as external, which misses workspace trait methods
  implemented for std types.
- **Derefs and auto-traits are invisible**: a method reached through `Deref`, a blanket impl or
  a derive is not linked.
- **Trait dispatch**: `x.adjust()` on a `dyn PriceRule` lists the trait method and every impl
  as candidates; it never picks one.
- **Macros**: only identifiers followed by `(`, paths, and `{name}` in the format-string
  argument of the std formatting macros (`format!`, `print*!`, `write*!`, `panic!`, `assert*!`
  ...) are seen. Strings passed to any other macro are data. Anything a macro generates is
  invisible, and an inline format argument inside a user-defined formatting macro is missed
  (after a rename that is a compile error, not a silent change).

Consequences: `callers:` can under-report (missed references) and its `ambiguous` rows
over-report; `rename` rewrites exactly resolved sites only, lists `likely` and ambiguous ones,
and relies on cargo check to refuse the patch if that was not enough. The `rename_reports_ambiguous_sites`
test shows this on purpose.

## Departures from the design document

- **`dryrun` is a block** (`dryrun ... commit`) rather than `dryrun <op>` on one line, so one
  parser serves both and a patch can be dry-run unchanged.
- **Added `set D @new`, `del`, `read`, `q check`, `checkpoint`.** Without add and delete, arm (a)
  cannot do ordinary tasks; `read` and `q check` are explained above.
- **Unique-suffix lookup in queries** (`q card order_total`), never in patches.
- **Guards and names include doc comments and attributes**, because `set` replaces them too.
- **The read set is what queries showed the session**, kept in the state directory, not a
  server-side transaction; a session's own interface changes must be re-read (see Write skew).
- **`rename` refuses names already in use** (`P409 name-in-use`); the design has no such rule.
- **Default budget 2000** rather than unlimited, so no query is silently unbounded.
- The design's canonical two-space view is not applied; code is shown as written, dedented.
