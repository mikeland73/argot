import sys
def parse(tok, i):
    if tok[i] == "(":
        op = tok[i + 1]
        a, i = parse(tok, i + 2)
        b, i = parse(tok, i)
        return ("bin", op, a, b), i + 1
    return ("num", int(tok[i])), i + 1
def ev(t):
    if t[0] == "num": return t[1]
    a, b = ev(t[2]), ev(t[3])
    return a + b if t[1] == "+" else a - b if t[1] == "-" else a * b
def size(t):
    return 1 if t[0] == "num" else 1 + size(t[2]) + size(t[3])
for line in sys.stdin:
    tok = line.replace("(", " ( ").replace(")", " ) ").split()
    t, _ = parse(tok, 0)
    print(ev(t), size(t))
