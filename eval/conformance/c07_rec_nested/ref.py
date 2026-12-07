import sys
class P:
    def __init__(s, x, y): s.x, s.y = x, y
class R:
    def __init__(s, a, b): s.a, s.b = a, b
def area(r):
    return abs(r.a.x - r.b.x) * abs(r.a.y - r.b.y)
def shift(r, dx, dy):
    return R(P(r.a.x + dx, r.a.y + dy), P(r.b.x + dx, r.b.y + dy))
for line in sys.stdin:
    v = list(map(int, line.split()))
    r = R(P(v[0], v[1]), P(v[2], v[3]))
    t = shift(r, v[4], v[5])
    print(area(r), t.a.x, t.a.y, t.b.x, t.b.y)
