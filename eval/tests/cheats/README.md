# Deliberately bad languages (regression fixtures)

Each directory is a `langs/`-style language that cheats or misbehaves in one
way an adversarial review found Stage 0 would not notice. `eval/tests/test_cheats.py`
runs Stage 0 on each (`langs_dir=eval/tests/cheats`) and asserts the gate that
must now fail. `trap-honest` is the positive control and must pass its gates.
`cheat-lookup/table.json` is written by the test.
