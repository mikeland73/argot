# c10_sum_expr_tree

Category: records and sum types

Each line is an arithmetic expression in prefix form: an integer, or `(OP E1 E2)` with OP one of `+ - *`. Parse it into a recursive sum type (number / binary node) and print its value. Then print the number of nodes in the tree, on the same line after a space.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
