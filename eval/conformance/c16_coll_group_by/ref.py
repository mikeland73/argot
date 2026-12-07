import sys
g = {}
for line in sys.stdin:
    n = line.strip()
    if n:
        g.setdefault(n[0], []).append(n)
for k in sorted(g):
    print("%s: %s" % (k, ",".join(g[k])))
