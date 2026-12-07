# c27_err_partial_failure

Category: errors

Each line is a batch of integers to add to an account balance that starts at 0. A batch is applied all-or-nothing: if any entry would make the balance negative at that point, the whole batch is undone and `rolled back` is printed; otherwise print the new balance. Finish with `final B applied A rejected R`.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
