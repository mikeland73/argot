# c06_rec_point_update

Category: records and sum types

A point is a record with integer fields x and y, starting at (0, 0). Commands: `move DX DY` produces a new point; `save` remembers the current point; `show` prints the current point as `x y`; `saved` prints the remembered point. Saving must copy the value: later moves do not change the saved point.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
