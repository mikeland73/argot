# c30_mod_private_state

Category: modules

STRUCTURE REQUIREMENT: a module `bounded` exports `new(capacity)`, `push`, `len` and `total`; its representation and its helper for evicting the oldest element are private to the module. Main: line 1 is the capacity; each further integer is pushed (evicting the oldest when full) and `len total` is printed after each push.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
