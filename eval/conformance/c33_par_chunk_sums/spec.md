# c33_par_chunk_sums

Category: one concurrency primitive

The work must be divided among concurrently running tasks using the language's concurrency primitive; the output must be identical on every run. Read integers. Split them into 4 consecutive chunks whose sizes differ by at most one (earlier chunks are the larger ones). Sum each chunk in its own task. Print the four sums in chunk order on one line, then the grand total.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
