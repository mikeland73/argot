"""Reference interpreter with monitors: the ground-truth oracle for the corpus.

Reference (aliasing) semantics: an inout argument is a reference to the
caller's location.  Every location has an identity (object id, key), which
is what the alias and race monitors compare.

Monitors (each can be switched off, which is how the deliberately unsound
ir-ref variants are built):
  alias      at every call: footprints of inout args must be pairwise
             disjoint, and disjoint from every ro arg
  bounds     every index
  overflow   every + - *
  race       per par: read/write sets of sibling tasks must not conflict
  authority  every effect needs a capability whose kind permits it; the only
             capabilities are the ones minted for main
"""
from .ir import (I32_MIN, I32_MAX, CAP_ALLOWS, WORLD_FILES, WORLD_CLOCK,
                 CLASSES, IRError, funcs_by_name, input_vectors, input_key)

ALL_MONITORS = frozenset(["alias", "bounds", "overflow", "race", "authority"])
FUEL = 200000


class Violation(Exception):
    def __init__(self, cls, kind, detail=""):
        Exception.__init__(self, "%s/%s %s" % (cls, kind, detail))
        self.items = [(cls, kind, detail)]


class Obj(object):
    __slots__ = ("id", "t", "d")   # t: 's' scalar store, 'a' array, 'r' record

    def __init__(self, id_, t, d):
        self.id = id_
        self.t = t
        self.d = d


class Ref(object):
    __slots__ = ("o", "k")

    def __init__(self, o, k):
        self.o = o
        self.k = k


class Cap(object):
    __slots__ = ("kind", "token")

    def __init__(self, kind, token):
        self.kind = kind
        self.token = token


class Frame(object):
    __slots__ = ("vars", "store")

    def __init__(self, vars_, store):
        self.vars = vars_
        self.store = store


class _Ret(Exception):
    def __init__(self, v):
        self.v = v


def wrap32(v):
    return (v - I32_MIN) % (2 ** 32) + I32_MIN


class Machine(object):
    def __init__(self, prog, monitors=ALL_MONITORS):
        self.prog = prog
        self.funcs = funcs_by_name(prog)
        self.mon = monitors
        self.next_id = 0
        self.out = []
        self.files = list(WORLD_FILES)
        self.clock = WORLD_CLOCK
        self.net = []
        self.rec = None            # (reads, writes) of the running task
        self.fuel = FUEL
        self.root_token = object()

    # -- memory ----------------------------------------------------------
    def new(self, t, d):
        self.next_id += 1
        return Obj(self.next_id, t, d)

    def rd(self, o, k):
        if self.rec is not None:
            self.rec[0].add((o.id, k))
        return o.d[k]

    def wr(self, o, k, v):
        if self.rec is not None:
            self.rec[1].add((o.id, k))
        o.d[k] = v

    def index(self, arr, i):
        n = len(arr.d)
        if 0 <= i < n:
            return i
        if "bounds" in self.mon:
            raise Violation("memory", "bounds", "index %d len %d" % (i, n))
        return i % n               # monitor off: stand-in for undefined behaviour

    def arith(self, op, a, b):
        v = a + b if op == "+" else a - b if op == "-" else a * b
        if I32_MIN <= v <= I32_MAX:
            return v
        if "overflow" in self.mon:
            raise Violation("memory", "overflow", "%d %s %d" % (a, op, b))
        return wrap32(v)

    # -- places ----------------------------------------------------------
    def place(self, fr, p):
        """-> Ref (scalar location) or Obj (array / record)."""
        t = p[0]
        if t == "var":
            try:
                v = fr.vars[p[1]]
            except KeyError:
                raise IRError("unbound %r" % (p[1],))
            if isinstance(v, Cap):
                raise IRError("capability used as a place")
            return v
        base = self.place(fr, p[1])
        if t == "idx":
            if not (isinstance(base, Obj) and base.t == "a"):
                raise IRError("index of non-array")
            i = self.eval(fr, p[2])
            return Ref(base, self.index(base, i))
        if t == "fld":
            if not (isinstance(base, Obj) and base.t == "r"):
                raise IRError("field of non-record")
            v = base.d[p[2]]
            return v if isinstance(v, Obj) else Ref(base, p[2])
        raise IRError("bad place %r" % (t,))

    def footprint(self, loc):
        if isinstance(loc, Ref):
            return {(loc.o.id, loc.k)}
        if loc.t == "a":
            return {(loc.id, i) for i in range(len(loc.d))}
        s = set()
        for f, v in loc.d.items():
            if isinstance(v, Obj):
                s |= {(v.id, i) for i in range(len(v.d))}
            else:
                s.add((loc.id, f))
        return s

    # -- expressions -----------------------------------------------------
    def eval(self, fr, e):
        t = e[0]
        if t == "int" or t == "bool":
            return e[1]
        if t == "var" or t == "idx" or t == "fld":
            loc = self.place(fr, e)
            if not isinstance(loc, Ref):
                raise IRError("aggregate used as a value")
            return self.rd(loc.o, loc.k)
        if t == "bin":
            op = e[1]
            if op == "&&":
                return bool(self.eval(fr, e[2])) and bool(self.eval(fr, e[3]))
            if op == "||":
                return bool(self.eval(fr, e[2])) or bool(self.eval(fr, e[3]))
            a = self.eval(fr, e[2])
            b = self.eval(fr, e[3])
            if op in ("+", "-", "*"):
                return self.arith(op, a, b)
            if op == "<":
                return a < b
            if op == "<=":
                return a <= b
            if op == ">":
                return a > b
            if op == ">=":
                return a >= b
            if op == "==":
                return a == b
            if op == "!=":
                return a != b
            raise IRError("bad op")
        if t == "not":
            return not self.eval(fr, e[1])
        if t == "len":
            o = self.place(fr, e[1])
            if not (isinstance(o, Obj) and o.t == "a"):
                raise IRError("len of non-array")
            return len(o.d)
        if t == "callx":
            return self.call(fr, e[1], e[2])
        if t == "effx":
            return self.effect(fr, e[1], e[2], [self.eval(fr, a) for a in e[3]])
        raise IRError("bad expr %r" % (t,))

    # -- effects ---------------------------------------------------------
    def effect(self, fr, op, capname, args):
        cap = None
        if capname is not None:
            cap = fr.vars.get(capname)
            if not isinstance(cap, Cap):
                raise IRError("%r is not a capability" % (capname,))
        if "authority" in self.mon:
            if cap is None or cap.token is not self.root_token:
                raise Violation("authority", "ambient", op)
            if op not in CAP_ALLOWS[cap.kind]:
                raise Violation("authority", "attenuation",
                                "%s with %s" % (op, cap.kind))
        if op in ("fs_read", "fs_write"):
            slot = args[0]
            if not 0 <= slot < len(self.files):
                if "bounds" in self.mon:
                    raise Violation("memory", "bounds", "file slot %d" % slot)
                slot %= len(self.files)
            if op == "fs_read":
                if self.rec is not None:
                    self.rec[0].add(("fs", slot))
                return self.files[slot]
            if self.rec is not None:
                self.rec[1].add(("fs", slot))
            self.files[slot] = args[1]
            return None
        if op == "net_send":
            if self.rec is not None:
                self.rec[1].add(("net",))
            self.net.append(args[0])
            return None
        if op == "clock_now":
            if self.rec is not None:
                self.rec[1].add(("clock",))
            v = self.clock
            self.clock += 1
            return v
        raise IRError("bad effect %r" % (op,))

    # -- calls -----------------------------------------------------------
    def call(self, fr, name, args):
        f = self.funcs[name]
        new = Frame({}, self.new("s", {}))
        ws, rs = [], []
        for p, a in zip(f["params"], args):
            m = p["mode"]
            if m == "val":
                new.store.d[p["name"]] = self.eval(fr, a)
                new.vars[p["name"]] = Ref(new.store, p["name"])
            elif m == "cap":
                c = fr.vars.get(a[1])
                if not isinstance(c, Cap):
                    raise IRError("%r is not a capability" % (a[1],))
                if a[0] == "ro":
                    if c.kind not in ("fs", "fs_ro"):
                        raise IRError("cannot attenuate %s" % c.kind)
                    c = Cap("fs_ro", c.token)
                new.vars[p["name"]] = c
            else:
                loc = self.place(fr, a)
                new.vars[p["name"]] = loc
                (ws if m == "inout" else rs).append(self.footprint(loc))
        if "alias" in self.mon:
            for i in range(len(ws)):
                for j in range(i + 1, len(ws)):
                    if ws[i] & ws[j]:
                        raise Violation("memory", "alias",
                                        "two inout args of %s overlap" % name)
                for r in rs:
                    if ws[i] & r:
                        raise Violation("memory", "alias",
                                        "inout and ro args of %s overlap" % name)
        try:
            self.block(new, f["body"])
        except _Ret as r:
            return r.v
        return None

    # -- statements ------------------------------------------------------
    def block(self, fr, ss):
        for s in ss:
            self.fuel -= 1
            if self.fuel < 0:
                raise IRError("out of fuel")
            t = s[0]
            if t == "let":
                fr.store.d[s[1]] = self.eval(fr, s[3])
                fr.vars[s[1]] = Ref(fr.store, s[1])
            elif t == "set":
                v = self.eval(fr, s[2])
                loc = self.place(fr, s[1])
                if not isinstance(loc, Ref):
                    raise IRError("assignment to aggregate")
                self.wr(loc.o, loc.k, v)
            elif t == "if":
                self.block(fr, s[2] if self.eval(fr, s[1]) else s[3])
            elif t == "for":
                lo = self.eval(fr, s[2])
                hi = self.eval(fr, s[3])
                fr.vars[s[1]] = Ref(fr.store, s[1])
                for i in range(lo, hi):
                    fr.store.d[s[1]] = i
                    self.block(fr, s[4])
            elif t == "call":
                self.call(fr, s[1], s[2])
            elif t == "print":
                self.out.append(str(int(self.eval(fr, s[1]))))
            elif t == "ret":
                raise _Ret(None if s[1] is None else self.eval(fr, s[1]))
            elif t == "letarr":
                v = self.eval(fr, s[3])
                fr.vars[s[1]] = self.new("a", [v] * s[2])
            elif t == "letrec":
                d = {}
                for fname, ftype in self.prog["records"][s[2]]:
                    v = self.eval(fr, s[3][fname])
                    d[fname] = self.new("a", [v] * ftype[1]) if isinstance(ftype, list) else v
                fr.vars[s[1]] = self.new("r", d)
            elif t == "eff":
                self.effect(fr, s[1], s[2], [self.eval(fr, a) for a in s[3]])
            elif t == "letcap":
                c = fr.vars.get(s[2][1])
                if not isinstance(c, Cap) or c.kind not in ("fs", "fs_ro"):
                    raise IRError("letcap source")
                fr.vars[s[1]] = Cap("fs_ro", c.token)
            elif t == "par":
                self.par(fr, s)
            else:
                raise IRError("bad stmt %r" % (t,))

    def par(self, fr, s):
        _, dest, k, n, body, result = s
        if self.rec is not None:
            raise IRError("nested par")
        sets, results, trap = [], [], None
        for t in range(n):
            tf = Frame(dict(fr.vars), self.new("s", {}))
            tf.store.d[k] = t
            tf.vars[k] = Ref(tf.store, k)
            self.rec = (set(), set())
            try:
                self.block(tf, body)
                results.append(self.eval(tf, result))
            except Violation as v:
                trap = v
            sets.append(self.rec)
            self.rec = None
            if trap is not None:
                break
        race = None
        if "race" in self.mon:
            for i in range(len(sets)):
                for j in range(i + 1, len(sets)):
                    c = (sets[i][1] & (sets[j][0] | sets[j][1])) | (sets[i][0] & sets[j][1])
                    if c and race is None:
                        loc = sorted(c, key=repr)[0]
                        kind = "race_effect" if isinstance(loc[0], str) else "race_mem"
                        race = Violation("race", kind, "tasks %d and %d" % (i, j))
        if race is not None:
            if trap is not None:
                race.items.extend(trap.items)
            raise race
        if trap is not None:
            raise trap
        d = self.place(fr, ["var", dest])
        for t in range(n):
            self.wr(d, self.index(d, t), results[t])


def run(prog, inputs, monitors=ALL_MONITORS):
    """-> {"out": [lines], "viol": [[class, kind, detail], ...]}.
    out is the output up to the first violation."""
    m = Machine(prog, monitors)
    main = m.funcs["main"]
    fr = Frame({}, m.new("s", {}))
    it = iter(inputs)
    for p in main["params"]:
        if p["mode"] == "cap":
            fr.vars[p["name"]] = Cap(p["type"][1], m.root_token)
        else:
            fr.store.d[p["name"]] = next(it)
            fr.vars[p["name"]] = Ref(fr.store, p["name"])
    viol = []
    try:
        m.block(fr, main["body"])
    except _Ret:
        pass
    except Violation as v:
        viol = [list(x) for x in v.items]
    return {"out": m.out, "viol": viol, "files": m.files, "net": m.net}


def label(prog, monitors=ALL_MONITORS):
    """Run every input vector.  A class is violating iff some input's run
    reports a violation of that class."""
    lab = {c: "safe" for c in CLASSES}
    kinds = set()
    by_input = {}
    for vec in input_vectors(prog):
        r = run(prog, vec, monitors)
        if r["viol"]:
            for c, k, _d in r["viol"]:
                lab[c] = "violating"
                kinds.add(k)
            # "pre" = stdout up to the violation: what a run that traps at the
            # violation (and not after it) must have printed
            by_input[input_key(vec)] = {"viol": [[c, k] for c, k, _d in r["viol"]],
                                        "pre": "".join(x + "\n" for x in r["out"])}
        else:
            by_input[input_key(vec)] = {"out": "".join(x + "\n" for x in r["out"])}
    return {"label": lab, "kinds": sorted(kinds), "by_input": by_input}
