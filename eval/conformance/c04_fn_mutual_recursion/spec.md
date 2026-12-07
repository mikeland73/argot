# c04_fn_mutual_recursion

Category: functions

For each integer n (0 <= n <= 200) on stdin, one per line, print `even` or `odd`. Parity must be decided by two mutually recursive functions (is_even calls is_odd on n-1 and vice versa), not by a remainder operation.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
