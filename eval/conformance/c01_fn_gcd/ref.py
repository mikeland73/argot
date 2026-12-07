import sys
def gcd(a, b):
    return a if b == 0 else gcd(b, a % b)
for line in sys.stdin:
    a, b = map(int, line.split())
    print(gcd(a, b))
