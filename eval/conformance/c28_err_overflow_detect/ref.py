import sys
LO, HI = -2**63, 2**63 - 1
def f(v):
    return str(v) if LO <= v <= HI else "overflow"
for line in sys.stdin:
    a, b = map(int, line.split())
    print(f(a + b), f(a * b))
