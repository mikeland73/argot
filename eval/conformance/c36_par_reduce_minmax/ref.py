import sys
from concurrent.futures import ThreadPoolExecutor
def mm(line):
    xs = [int(x) for x in line.split()]
    return min(xs), max(xs)
lines = [l for l in sys.stdin.read().split("\n") if l]
with ThreadPoolExecutor(4) as ex:
    rs = list(ex.map(mm, lines))
for lo, hi in rs:
    print(lo, hi)
print(min(r[0] for r in rs), max(r[1] for r in rs))
