# c31_mod_shared_type

Category: modules

STRUCTURE REQUIREMENT: module `money` defines an amount type (whole units and hundredths); module `parse` turns text like `12.05` into it; module `fmt` renders it; main uses all three. Sum the amounts on stdin (one per line, always two decimals, non-negative) and print the total with two decimals.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
