## Language name shortlist

**Brainstormed (32):** stanch, mortise, tenon, sooth, assay, hasp, anneal, avow, aver, surety, writ, plinth, vouch, attest, warrant, tally, sinter, cairn, sigil, seal, keel, rivet, plumb, datum, pact, verity, temper, hallmark, notary, oath, tenet, ingot.

**Dropped after checks:** `aver` (existing language for auditable AI-written code, https://github.com/jasisz/aver, crate `aver-lang`), `surety` (crates.io placeholder literally described as "an agent-native language... a checker is the referee", https://crates.io/crates/surety), `writ` (scripting language, https://github.com/forge18/writ), `plinth` (Cardano's Plinth language, https://www.iog.io/papers/plinth-a-plugin-powered-language-built-on-haskell-experience-report), `vouch` (https://github.com/mitchellh/vouch, 5.2k stars).

None of the 8 below is a Unix command (`command -v` on macOS found nothing; Linux not checked). The bare GitHub handle `github.com/<name>` is taken for all 8. Tokenizer counts could not be verified.

| Name | Rationale | Collisions found | Verdict |
|---|---|---|---|
| **stanch** | Stop a leak; "staunch" = firm | No language found. crates.io and PyPI free. npm: small log-dedup package (https://www.npmjs.com/package/stanch). GitHub user `stanch` (author of reftree). Lookalike: Stanza language. | clean |
| **mortise** | Joint that only fits if exact; checked interfaces | No language found. Dormant 2022 crate (https://crates.io/crates/mortise), npm terminal emulator, PyPI state-machine framework, https://github.com/mortise-org/mortise (33 stars). | minor |
| **tenon** | Mate of mortise; proof fitting code | No language found by search, but GitHub org `tenon-lang` exists (1 repo; contents could not be verified). Tenon.io accessibility company; dormant crate; PyPI captcha solver; Juannie-PP/tenon (195 stars). | minor |
| **sooth** | Truth | No language found. Crate `sooth` is an active flaky-test prover (https://crates.io/crates/sooth); PyPI `sooth` is hallucination detection for AI text, an adjacent domain. | minor |
| **assay** | Test metal for purity | No language found. Crate `assay`, a Rust testing macro with 81k downloads (https://github.com/mgattozzi/assay); Ruby assertions framework; `assay-it` Go CLI (https://github.com/assay-it/assay-it); crate `assay-lua`. | minor (crowded) |
| **hasp** | Latch that takes a lock; capability security | Two small Lisp-in-Haskell projects (https://github.com/aldld/hasp, https://github.com/aliclark/hasp); https://github.com/gethasp/hasp (325 stars); openHASP (1k stars); crate `hasp` secrets library. Also Thales Sentinel HASP licence dongles (from memory, not searched). | minor |
| **anneal** | Harden by controlled process | ML compiler with an `anneal` CLI (https://github.com/georgebuilds/anneal, 29 stars); npm `anneal` TypeScript runner (2026); PyPI annealing library; old crate. | minor |
| **avow** | Declare as true | PyPI `avow-verify` ships an `avow` CLI with `avow verify` (https://pypi.org/project/avow-verify/); near-homophone "Vow", a language for agentic coding (https://github.com/vow-lang). | blocked (near) |

### Top 3

1. **stanch** — the only candidate with no language, no notable project, and crates.io and PyPI both free; 6 letters, though the stanch/staunch spelling may cause typos.
2. **mortise** — the strongest metaphor (parts that only join if they fit exactly) and every collision is dormant or tiny; 7 letters is the upper limit.
3. **tenon** — 5 letters and easy to type, pairs with mortise for a sub-tool, but inspect the `tenon-lang` GitHub org before committing.

Sources: registry status came from the crates.io, npm, PyPI and GitHub APIs; language collisions from web search ("<name> programming language / lang / CLI github"). Absence in search is not proof of absence, and trademarks were not checked.

## Decision

**argot** was chosen on 2026-12-02: a group's private language, opaque to outsiders. It came from a second batch. A quick check found packages named `argot` on crates.io, npm and PyPI and one 1-star hobby command language on GitHub; no established programming language uses the name. Trademarks were not checked.
