import json, sys
LO, HI = -2**63, 2**63 - 1
class E(Exception): pass
def tokenize(s):
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == " ":
            i += 1
        elif c in "+-*/()":
            out.append(c); i += 1
        elif "0" <= c <= "9":
            j = i
            while j < len(s) and "0" <= s[j] <= "9":
                j += 1
            out.append(int(s[i:j])); i = j
        else:
            raise E("syntax")
    return out
def parse(tok):
    pos = [0]
    def peek(): return tok[pos[0]] if pos[0] < len(tok) else None
    def take(): pos[0] += 1; return tok[pos[0] - 1]
    def atom():
        t = peek()
        if t is None: raise E("syntax")
        if isinstance(t, int): take(); return ("n", t)
        if t == "-": take(); return ("neg", atom())
        if t == "(":
            take(); e = expr()
            if peek() != ")": raise E("syntax")
            take(); return e
        raise E("syntax")
    def term():
        e = atom()
        while peek() in ("*", "/") and not isinstance(peek(), int):
            op = take(); e = (op, e, atom())
        return e
    def expr():
        e = term()
        while peek() in ("+", "-") and not isinstance(peek(), int):
            op = take(); e = (op, e, term())
        return e
    e = expr()
    if pos[0] != len(tok): raise E("syntax")
    return e
def chk(v):
    if v < LO or v > HI: raise E("overflow")
    return v
def ev(e):
    if e[0] == "n": return chk(e[1])
    if e[0] == "neg": return chk(-ev(e[1]))
    a = ev(e[1]); b = ev(e[2])
    if e[0] == "+": return chk(a + b)
    if e[0] == "-": return chk(a - b)
    if e[0] == "*": return chk(a * b)
    if b == 0: raise E("div_by_zero")
    q = abs(a) // abs(b)
    return chk(q if (a < 0) == (b < 0) else -q)
res = []
for s in json.load(sys.stdin)["exprs"]:
    try:
        res.append({"ok": ev(parse(tokenize(s)))})
    except E as x:
        res.append({"error": str(x)})
json.dump({"results": res}, sys.stdout)
