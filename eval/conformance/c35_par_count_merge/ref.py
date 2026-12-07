import sys
from concurrent.futures import ThreadPoolExecutor
def count(line):
    c = {}
    for w in line.split():
        c[w] = c.get(w, 0) + 1
    return c
lines = [l for l in sys.stdin.read().split("\n") if l]
with ThreadPoolExecutor(4) as ex:
    parts = list(ex.map(count, lines))
tot = {}
for p in parts:
    for w, n in p.items():
        tot[w] = tot.get(w, 0) + n
for w in sorted(tot):
    print(w, tot[w])
