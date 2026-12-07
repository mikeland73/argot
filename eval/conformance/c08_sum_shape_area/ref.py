import sys
def parse(p):
    if p[0] == "square" and len(p) == 2: return ("square", int(p[1]))
    if p[0] == "rect" and len(p) == 3: return ("rect", int(p[1]), int(p[2]))
    if p[0] == "right_triangle" and len(p) == 3: return ("tri", int(p[1]), int(p[2]))
    return None
def area2(s):
    match s:
        case ("square", a): return 2 * a * a
        case ("rect", w, h): return 2 * w * h
        case ("tri", a, b): return a * b
for line in sys.stdin:
    s = parse(line.split())
    print("unknown shape" if s is None else area2(s))
