# c24_err_parse_int

Category: errors

For each line print `ok N` if the line (after trimming spaces) is a decimal integer with an optional leading minus sign that fits in 64-bit signed range, otherwise `error: not a number`. The program must not stop at the first bad line.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
