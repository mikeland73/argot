import sys
def is_even(n):
    return True if n == 0 else is_odd(n - 1)
def is_odd(n):
    return False if n == 0 else is_even(n - 1)
for line in sys.stdin:
    print("even" if is_even(int(line)) else "odd")
