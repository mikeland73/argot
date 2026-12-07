import sys
from concurrent.futures import ThreadPoolExecutor
def f(s):
    return sum(int(c) ** 2 for c in s)
xs = sys.stdin.read().split()
with ThreadPoolExecutor(4) as ex:
    for r in ex.map(f, xs):
        print(r)
