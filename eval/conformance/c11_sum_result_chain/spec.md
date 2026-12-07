# c11_sum_result_chain

Category: records and sum types

Each line holds three tokens A B C. Compute (A / B) / C with integer division truncating toward zero. If any token is not a decimal integer print `parse error`; if a divisor is zero print `div by zero`. Each step must return a success-or-error value that the next step consumes; parse errors take precedence over division errors.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
