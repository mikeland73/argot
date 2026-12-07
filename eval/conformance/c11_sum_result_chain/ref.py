import sys
def parse(s):
    try:
        return ("ok", int(s))
    except ValueError:
        return ("err", "parse error")
def div(a, b):
    if b == 0:
        return ("err", "div by zero")
    q = abs(a) // abs(b)
    return ("ok", q if (a < 0) == (b < 0) else -q)
for line in sys.stdin:
    rs = [parse(t) for t in line.split()]
    bad = [r for r in rs if r[0] == "err"]
    if bad:
        print(bad[0][1]); continue
    r = div(rs[0][1], rs[1][1])
    if r[0] == "ok":
        r = div(r[1], rs[2][1])
    print(r[1])
