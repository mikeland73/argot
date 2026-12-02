# Argot

A programming language written and read only by coding agents.

Status: research and design. No prototype exists yet.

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

## Next steps

1. Build the two cheapest prototypes (Rust-subset dialect, graph protocol over Rust) and the evaluation harness's Stage 0.
2. Build the value-semantics text language.
3. Run Stage 1 on the dev task set and decide what advances.
