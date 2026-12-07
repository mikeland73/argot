# c40_io_two_streams

Category: an I/O boundary

Each input line is `LEVEL message`. Lines with LEVEL `out` have their message written to standard output; lines with LEVEL `err` have their message written to standard error only. After the input ends print `out N err M` on standard output. Only standard output is compared; exit status must be 0.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
