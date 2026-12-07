# c37_io_number_lines

Category: an I/O boundary

Copy standard input to standard output, prefixing each line with its 1-based number and a colon and space. Finish with a line `lines N bytes B` where B counts the input bytes including newlines. The final input line may lack a newline; it still counts as a line and is printed with one.

Input: `stdin`. Expected standard output: `expected_stdout`. Expected exit status: 0. Reference implementation: `ref.py` (Python).
