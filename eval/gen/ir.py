"""Neutral core IR for the checker corpus (docs/evaluation.md section 3).

A program is a JSON-serialisable dict:

  {"records": {"R0": [["a", "int"], ["xs", ["arr", 3]]]},
   "funcs":   [func, ...],            # one of them is named "main"
   "inputs":  2,                      # main receives in0..in{k-1}
   "domain":  5}                      # each input ranges over 0..domain-1

  func  = {"name", "params": [param], "ret": "int" | None, "body": [stmt]}
  param = {"name", "type", "mode"}    mode: "val" | "inout" | "ro" | "cap"
  type  = "int" | "bool" | ["arr", n|None] | ["rec", name] | ["cap", kind]

Capability kinds: "fs" (read+write), "fs_ro" (read only), "net", "clock".
main receives the root capabilities under the names fs, net, clock.

Statements (lists, first element is the tag):
  ["let", name, "int"|"bool", expr]
  ["letarr", name, n, expr]                 array of n ints, all = expr
  ["letrec", name, recname, {field: expr}]  array fields are filled with expr
  ["letcap", name, ["ro", capname]]         local read-only view of an fs cap
  ["set", place, expr]                      rhs evaluated first, then place
  ["if", cond, then_stmts, else_stmts]
  ["for", var, lo, hi, body]                lo/hi evaluated once; hi exclusive
  ["call", fname, args]
  ["ret", expr | None]
  ["print", expr]                           int, one per line
  ["eff", op, capname | None, args]         fs_write(slot, v) | net_send(v)
  ["par", dest, k, n, body, result]         fork-join: n tasks, task k runs
                                            body then yields result; after the
                                            join dest[k] = result_k in order
Expressions:
  ["int", v] ["bool", b] ["var", x] ["idx", place, e] ["fld", place, f]
  ["len", place] ["bin", op, a, b] ["not", a]
  ["callx", fname, args] ["effx", op, capname | None, args]
       effx ops: fs_read(slot) | clock_now()
Places: ["var", x] | ["idx", place, e] | ["fld", place, f]
Call arguments, by parameter mode:
  val -> expr; inout / ro -> place; cap -> ["cap", name] | ["ro", name]
  (["ro", name] attenuates an fs capability to fs_ro).

Semantics that the monitors define (see ir_interp.py):
  memory    alias    two arguments of one call overlap and one is inout
            bounds   index outside the array
            overflow + - * leaves the signed 32-bit range
  race      race_mem     sibling tasks touch the same location, one writes
            race_effect  same, for the file slots / network / clock
  authority ambient      effect performed with no capability
            attenuation  effect not permitted by the capability's kind
"""

I32_MIN = -(2 ** 31)
I32_MAX = 2 ** 31 - 1

CLASSES = ("memory", "race", "authority")
KINDS = {
    "memory": ("alias", "bounds", "overflow"),
    "race": ("race_mem", "race_effect"),
    "authority": ("ambient", "attenuation"),
}
KIND_CLASS = {k: c for c, ks in KINDS.items() for k in ks}

CAP_ALLOWS = {
    "fs": ("fs_read", "fs_write"),
    "fs_ro": ("fs_read",),
    "net": ("net_send",),
    "clock": ("clock_now",),
}
WORLD_FILES = (10, 11, 12, 13)   # initial contents of file slots 0..3
WORLD_CLOCK = 100

ARITH = ("+", "-", "*")
CMP = ("<", "<=", "==", "!=", ">", ">=")
LOGIC = ("&&", "||")


# -- constructors ---------------------------------------------------------
def I(n):
    return ["int", n]


def V(x):
    return ["var", x]


def B(op, a, b):
    return ["bin", op, a, b]


def IDX(p, e):
    return ["idx", p, e]


def FLD(p, f):
    return ["fld", p, f]


def LEN(p):
    return ["len", p]


def P(name, type_, mode=None):
    if mode is None:
        mode = "cap" if isinstance(type_, list) and type_[0] == "cap" else "val"
    return {"name": name, "type": type_, "mode": mode}


def F(name, params, ret, body):
    return {"name": name, "params": params, "ret": ret, "body": body}


def funcs_by_name(prog):
    return {f["name"]: f for f in prog["funcs"]}


def input_vectors(prog):
    import itertools
    return list(itertools.product(range(prog["domain"]), repeat=prog["inputs"]))


def input_key(vec):
    return " ".join(str(v) for v in vec)


def place_root(p):
    while p[0] != "var":
        p = p[1]
    return p[1]


class IRError(Exception):
    """The program is not valid IR (a generator bug, never a label)."""


def validate(prog):
    """Structural checks: known tags, arity, call targets, no recursion,
    no nested par, ret not inside par.  Raises IRError."""
    fs = funcs_by_name(prog)
    if "main" not in fs:
        raise IRError("no main")
    calls = {n: set() for n in fs}
    has_par = {n: False for n in fs}

    def expr(e, fn, inpar):
        t = e[0]
        if t in ("int", "bool", "var"):
            return
        if t in ("idx",):
            expr(e[1], fn, inpar); expr(e[2], fn, inpar)
        elif t in ("fld", "len"):
            expr(e[1], fn, inpar)
        elif t == "bin":
            if e[1] not in ARITH + CMP + LOGIC:
                raise IRError("bad op %r" % (e[1],))
            expr(e[2], fn, inpar); expr(e[3], fn, inpar)
        elif t == "not":
            expr(e[1], fn, inpar)
        elif t == "callx":
            call(e[1], e[2], fn, inpar)
        elif t == "effx":
            if e[1] not in ("fs_read", "clock_now"):
                raise IRError("bad effx %r" % (e[1],))
            for a in e[3]:
                expr(a, fn, inpar)
        else:
            raise IRError("bad expr tag %r" % (t,))

    def call(name, args, fn, inpar):
        if name not in fs:
            raise IRError("call to unknown %r" % (name,))
        if len(args) != len(fs[name]["params"]):
            raise IRError("arity mismatch calling %r" % (name,))
        calls[fn].add((name, inpar))
        for p, a in zip(fs[name]["params"], args):
            if p["mode"] == "cap":
                if a[0] not in ("cap", "ro"):
                    raise IRError("cap arg expected")
            else:
                expr(a, fn, inpar)

    def stmts(ss, fn, inpar):
        for s in ss:
            t = s[0]
            if t == "let":
                expr(s[3], fn, inpar)
            elif t == "letarr":
                if not isinstance(s[2], int) or s[2] < 1:
                    raise IRError("letarr length")
                expr(s[3], fn, inpar)
            elif t == "letrec":
                if s[2] not in prog["records"]:
                    raise IRError("unknown record")
                for e in s[3].values():
                    expr(e, fn, inpar)
            elif t == "letcap":
                if s[2][0] != "ro":
                    raise IRError("letcap source")
            elif t == "set":
                expr(s[1], fn, inpar); expr(s[2], fn, inpar)
            elif t == "if":
                expr(s[1], fn, inpar); stmts(s[2], fn, inpar); stmts(s[3], fn, inpar)
            elif t == "for":
                expr(s[2], fn, inpar); expr(s[3], fn, inpar); stmts(s[4], fn, inpar)
            elif t == "call":
                call(s[1], s[2], fn, inpar)
            elif t == "ret":
                if inpar:
                    raise IRError("ret inside par")
                if s[1] is not None:
                    expr(s[1], fn, inpar)
            elif t == "print":
                if inpar:
                    raise IRError("print inside par")
                expr(s[1], fn, inpar)
            elif t == "eff":
                if s[1] not in ("fs_write", "net_send"):
                    raise IRError("bad eff %r" % (s[1],))
                for a in s[3]:
                    expr(a, fn, inpar)
            elif t == "par":
                if inpar:
                    raise IRError("nested par")
                has_par[fn] = True
                stmts(s[4], fn, True); expr(s[5], fn, True)
            else:
                raise IRError("bad stmt tag %r" % (t,))

    for f in prog["funcs"]:
        stmts(f["body"], f["name"], False)

    # no recursion; nothing reachable from inside a par may contain a par
    def reach(n, seen, stack):
        if n in stack:
            raise IRError("recursion via %r" % (n,))
        if n in seen:
            return seen[n]
        stack.add(n)
        r = has_par[n]
        for (m, _inpar) in calls[n]:
            r = reach(m, seen, stack) or r
        stack.discard(n)
        seen[n] = r
        return r

    seen = {}
    for n in fs:
        reach(n, seen, set())
    for n in fs:
        for (m, inpar) in calls[n]:
            if inpar and seen[m]:
                raise IRError("par reachable from inside a par via %r" % (m,))
    return True
