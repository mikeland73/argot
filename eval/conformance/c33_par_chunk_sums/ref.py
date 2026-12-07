import sys
from concurrent.futures import ThreadPoolExecutor
xs = [int(x) for x in sys.stdin.read().split()]
n, k = len(xs), 4
sizes = [n // k + (1 if i < n % k else 0) for i in range(k)]
chunks, at = [], 0
for s in sizes:
    chunks.append(xs[at:at + s]); at += s
with ThreadPoolExecutor(4) as ex:
    sums = list(ex.map(sum, chunks))
print(" ".join(map(str, sums)))
print(sum(sums))
