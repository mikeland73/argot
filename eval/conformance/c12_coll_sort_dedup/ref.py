import sys
xs = [int(x) for x in sys.stdin.read().split()]
u = sorted(set(xs))
print(" ".join(map(str, u)))
print(len(xs) - len(u))
