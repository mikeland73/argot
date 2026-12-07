# argot-graph protocol (agent spec)

The program is a graph of **definitions** addressed by dotted names. You read it with `q`
records and change it with `patch` blocks. Everything is line-oriented: the first word of a
line is the record kind, code is raw Rust (never quoted or escaped).

## Invocation

```
argot-graph q slice pricing.order_total depth 2 budget 3000    # one record as arguments
argot-graph <<'END'                                            # or any number of records on stdin
patch
...
commit
END
```

The workspace is `--ws DIR` (or `ARGOT_WS`, default `.`). `patch`, `dryrun` and `q check` run
the compiler, so `cargo` must be on PATH. If several agents share a workspace, each must set
its own `ARGOT_SESSION=<id>` (or `--session <id>`): the tool remembers per session what it showed.

Exit status is 0 when every record succeeded. Lines starting with `err` or `rejected` are failures.

## Names

`namespace.name`: `pricing.line_total` (fn, struct, enum, const, trait, type),
`storage.Inventory.reserve` (method), `pricing.PriceRule.adjust` (trait method),
`pricing.VolumeRule.PriceRule.adjust` (method of a trait impl), `model.Order.impl` and
`pricing.VolumeRule.impl.PriceRule` (whole impl blocks), `pricing.tests.rounding` (inline module).
Top-level items of the library root have no prefix (`VERSION`). Queries also accept a unique
suffix (`order_total`); patches need the full name. An unknown name answers `err Q404` with
`did-you-mean` candidates.

Every definition has a **guard** `@xxxx` (4 characters, changes whenever its text changes) and an
**interface guard** (changes only when its signature changes, never on a body-only edit).

## Queries

All take `budget N` (tokens, counted as bytes/4; default 2000; values below 40 count as 40).
Output never exceeds the budget. If something was left out, the last line starts with
`truncated`. Never assume you saw everything when that line is present; raise the budget or
narrow with `ns:`.

If an answer starts with `warn parse-error ns P ...`, a file of namespace P has a syntax error:
definitions and references in P may be missing from **every** answer until it is fixed
(`q check` shows the error), and `rename` is refused.

| Record | Returns |
|---|---|
| `q index [ns:P]` | every namespace with its public signatures. Start here. |
| `q specs ns:P` | a card for every definition in namespaces under `P` |
| `q card D` | one card: guard, docs, signature, facts |
| `q slice D depth N` | `def` D with full text; `dep`: full text of everything D references directly; `iface`: signatures of what those reference, to depth N (default 2). Read this before editing D. |
| `q facts callers:D` / `callees:D` | who references D / what D references, with statement numbers |
| `q grep "REGEX" [ns:P]` | matching source lines, addressed as `hit <def> +<line offset>` |
| `q check` | all compiler diagnostics for the current state, and what changed since the last commit |

A card:

```
def pricing.tax_cents @t4s2
/// Tax on an amount, rounded half up to the nearest cent.
pub fn tax_cents(amount_cents: i64) -> i64
facts fn pub; iface @5pml; callers 2; callees 1
```

**Ambiguity is reported, not guessed.** Name resolution is syntactic. A method call whose
receiver type is unknown is marked `likely` (only one workspace method has that name; it may
still be a std method) or listed as `caller? ... ambiguous .total_units() candidates A B C` /
`ambiguous stmt 2 .adjust() candidates ...`. A plain name is ambiguous when a local of the same
name may be in effect (`ambiguous line_total candidates A or-local`) or a `use x::*` inside the
function may provide it (`or-glob`). Treat every candidate as possibly affected; `or-external`
means the only candidate may equally be a std method. The header `resolved N ambiguous M
likely L` counts only exact references as resolved. `stmt n` is the n-th top-level statement
of the function body; `sig` is the signature.

## Patches

```
patch
set pricing.tax_cents @t4s2
/// Tax on an amount, rounded down.
pub fn tax_cents(amount_cents: i64) -> i64 {
    amount_cents * TAX_BASIS_POINTS / 10_000
}
rename pricing.line_total pricing.gross_line_total
commit
```

- `set D @guard` + the **whole** new definition (docs and attributes included; they are
  replaced too). The code ends when its brackets balance (or at `;` for items without a body).
  Blank lines and any indentation are fine; lines inside a multi-line string literal are kept
  byte for byte (queries show them the same way, never re-indented). The text must be exactly
  one item defining the same name and kind (for an impl: the same type and trait).
- `set D @new` + code adds a definition: `ns.name` appends to that namespace,
  `ns.Type.method` adds to the existing `impl Type` block. New modules cannot be created.
- `del D @guard` removes a definition.
- `rename OLD NEW` changes the last name segment and rewrites every **exactly** resolved
  reference (calls, imports, types, macro arguments, `{name}` in format strings). `likely` and
  ambiguous sites are *not* rewritten; each is listed as `warn R010 ambiguous-site ...` and, if
  it really was a reference, shows up as a compiler error. Fix those sites with `set` in the
  same patch. NEW must be a name that occurs nowhere in the workspace (`err P409 name-in-use`
  otherwise; for a method: nowhere after `.` or `::`), because a name already in use could be
  silently rebound. Trait methods cannot be renamed.
- `read D @iface-guard` (optional) asserts that you know D's current interface. The iface guard
  is on the `facts` line of `q card D` and on `delta interface D changed iface @xxxx`.
- `commit` ends the block. Without it nothing happens.

A patch is **atomic**: all operations apply or none. It is rejected, with nothing written, when
- a guard is stale (`err P409 stale-guard ... current @yyyy`): the definition changed since
  you read it. Re-read it (`q slice D`), redo the edit, resend. Do not just swap in the new guard.
- a definition the patched code depends on has a different interface than the one this
  session was last shown (`err P412 read-set-changed`), whoever changed it, you included:
  re-read it (`q card D`), make sure your edit still fits, resend. After changing an interface
  yourself, either re-read it or add `read D @iface-guard` to later patches that depend on it.
- the build fails (`rejected P500 build-failed`): diagnostics follow; fix and resend the whole patch.
  `patch --allow-broken` applies it anyway (answer `ok c:N broken`), for multi-step changes.

`dryrun` instead of `patch` reports exactly what `patch` would, and never writes.

The answer to a commit or dryrun is the **fact delta**:

```
ok c:7
guard pricing.tax_cents @euzn
delta interface pricing.tax_cents changed iface @k2vd
delta dependents 2 rechecked
delta diagnostics new 1 errors 0 warnings; total 1 errors 0 warnings
```

`guard` lines give the new guards of what you wrote (use them for follow-up edits);
`touched D @guard` lines give the new guards of definitions a rename rewrote.
`delta interface none changed` means a body-only edit: no caller's types can be affected.
`delta interface D changed` lists signatures that changed; `dependents` counts the definitions
referencing them. Also `delta added D`, `delta removed D`,
`delta renamed A -> B sites N files M`.

## Diagnostics

```
diag E0061 wrong-arg-count error def pricing.order_total
at stmt 2 expr tax_cents
why this function takes 2 arguments but 1 argument was supplied
help provide the argument: `(subtotal, /* i64 */)`
```

`diag <code> <slug> <error|warning> def <name>`, then `at stmt N expr <source>` (or
`at signature`), `why`, optional `help`. Codes are rustc's and stable. A diagnostic outside any
definition says `ns <namespace>` and `at item`. To repair: `q slice` the named definition,
`set` it, resend. After a patch only new diagnostics are listed; `q check` lists all.

## Error codes

`Q400` malformed query, `Q404` unknown definition, `P400` malformed patch (missing `commit`,
unbalanced code, duplicate target), `P403` patches disabled in this session, `P404` unknown
definition or namespace, `P409` stale guard / name exists or in use, `P412` read set changed,
`P422` text does not parse, is not one item or defines another name; rename in a workspace that does not parse, `P423` workspace locked, `P500` build
failed, `P501` operation not implemented (moves, trait-method renames), `P503` compiler unavailable.

## Working rules

1. `q index` once, then `q slice` the definition you will change. Do not read namespaces you do not need.
2. Send whole definitions with the guard you were shown; batch related edits in one patch.
3. Use `dryrun` before a signature change to see `dependents` first.
4. Read the delta: it is the list of consequences. A `truncated` line means there is more.
