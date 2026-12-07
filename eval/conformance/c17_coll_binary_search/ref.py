import sys
lines = sys.stdin.read().split("\n")
xs = [int(x) for x in lines[0].split()]
def find(v):
    lo, hi = 0, len(xs)
    while lo < hi:
        mid = (lo + hi) // 2
        if xs[mid] < v: lo = mid + 1
        else: hi = mid
    return lo if lo < len(xs) and xs[lo] == v else -1
for q in lines[1:]:
    if q.strip():
        print(find(int(q)))
