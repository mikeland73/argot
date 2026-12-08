# Argot

A programming language written and read only by coding agents.

Website: [argotlang.com](https://argotlang.com)

Status: early prototypes. Three prototypes and Stage 0 of the evaluation harness exist. The Rust-subset prototype passes Stage 0 on a 1,000-program corpus (the evaluation plan asks for 10,000); nothing has been measured with a model yet.

## Goals

- Agents can see the full picture without loading the whole program.
- Machine-checked memory safety, data-race freedom, and capability security.
- Low cost for agents to read and write, measured as session cost per verified success, not file size.

## Documents

| File | Contents |
|---|---|
| [docs/research.md](docs/research.md) | Truss, Vercel Zero, Lean 4, F*; evidence on what agents are good and bad at; survey of safety mechanisms |
| [docs/design.md](docs/design.md) | The common core, the four axes on which candidates differ, the prototypes to build, and a recommendation |
| [docs/designs/](docs/designs/) | Four candidate designs, each revised after adversarial review |
| [docs/reviews/](docs/reviews/) | The adversarial reviews, including the attacks each design had to close |
| [docs/evaluation.md](docs/evaluation.md) | The evaluation framework used to compare prototypes and pick one |
| [docs/names.md](docs/names.md) | Name candidates and collision checks |

## Code

| Directory | Contents |
|---|---|
| [prototypes/rust-subset/](prototypes/rust-subset/) | P2: `argot-rs`, a checker for a strict Rust subset hosted on `rustc`, with the `argot_std` capability library |
| [prototypes/graph-protocol/](prototypes/graph-protocol/) | P3: `argot-graph`, a query/patch protocol over an existing Rust codebase |
| [prototypes/value-text/](prototypes/value-text/) | P1: the new-syntax language with required proofs |
| [eval/](eval/) | Evaluation harness: program generator with ground-truth labels, Stage 0 gates, dev tasks, scoring. Recorded Stage 0 runs are in [eval/reports/](eval/reports/) |

Tooling is pinned with [devbox](https://www.jetify.com/devbox); run commands as `devbox run -- <cmd>` from the repository root.

## Next steps

1. Run Stage 0 against the value-text prototype.
2. Build the Stage 1 pieces that are still stubs (container, agents, oracles).
3. Run Stage 1 on the dev task set and decide what advances.
