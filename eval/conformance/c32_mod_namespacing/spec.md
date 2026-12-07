# c32_mod_namespacing

Category: modules

STRUCTURE REQUIREMENT: modules `metric` and `imperial` each export a function with the same name `describe(mm)`; main calls both by qualified name. For each integer length in millimetres print `<metric> / <imperial>` where metric is `N cm M mm` and imperial is `I in` with I the whole inches (25 mm per inch for this exercise).

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
