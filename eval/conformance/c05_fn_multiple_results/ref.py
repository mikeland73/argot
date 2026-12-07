import sys
def qr(a, b):
    return a // b, a % b
def lohi(a, b):
    return (a, b) if a <= b else (b, a)
for line in sys.stdin:
    a, b = map(int, line.split())
    if b == 0:
        print("div by zero")
        continue
    q, r = qr(a, b)
    lo, hi = lohi(a, b)
    print(q, r, lo, hi)
