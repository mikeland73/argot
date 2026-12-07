# c35_par_count_merge

Category: one concurrency primitive

The work must be divided among concurrently running tasks using the language's concurrency primitive; the output must be identical on every run. Each input line is a shard of words. Count words per shard concurrently, each task returning its own table; the parent merges the tables after the tasks finish. Print `word count` sorted by word.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
