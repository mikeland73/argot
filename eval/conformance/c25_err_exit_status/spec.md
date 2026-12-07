# c25_err_exit_status

Category: errors

Read positive integers, one per line, printing a running total after each. At the first line that is not a positive integer, print `fatal: line N` (N counts from 1) on standard output and terminate with exit status 2 without reading further. If all lines are valid, exit with status 0.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 2. Reference implementation: `ref.py` (Python).
