# c26_err_propagate

Category: errors

Each line passes through three stages: parse as an integer (failure: `parse: bad input`), validate 1 <= n <= 100 (failure: `range: N out of bounds`), compute 100 divided by n rounded down. Print the result or the first stage's error. Errors must be values that carry which stage failed and propagate to one reporting site; the stages do not print.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
