import sys
c = {}
for w in sys.stdin.read().split():
    c[w] = c.get(w, 0) + 1
for w, n in sorted(c.items(), key=lambda kv: (-kv[1], kv[0])):
    print(w, n)
