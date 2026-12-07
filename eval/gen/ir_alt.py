"""Second, independent evaluator used only to cross-check ir_interp's labels.

It shares no code with ir_interp and uses different techniques:

  inout      copy-in / copy-out (mutable value semantics), not references
  alias      syntactic: argument places are compared as concrete paths
             (root name + field names + evaluated indices); two paths overlap
             iff one is a prefix of the other
  authority  capability kinds are plain static tags
  race       no access sets at all: a par is re-executed under every
             interleaving of its tasks' top-level statements (exhaustively
             when the count is <= limit, otherwise all task orders plus a
             seeded sample) and a race is reported iff two schedules end in
             different states.  Divergence implies a real race; a race need
             not diverge, so this direction is a one-sided check.
"""
import copy
import itertools
import math
import random

from .ir import I32_MIN, I32_MAX, CAP_ALLOWS, WORLD_FILES, WORLD_CLOCK, IRError


class Trap(Exception):
    def __init__(self, cls, kind):
        Exception.__init__(self, "%s/%s" % (cls, kind))
        self.cls = cls
        self.kind = kind


class Return(Exception):
    def __init__(self, v):
        self.v = v


class Env(object):
    def __init__(self, parent=None):
        self.local = {}
        self.parent = parent

    def get(self, n):
        e = self
        while e is not None:
            if n in e.local:
                return e.local[n]
            e = e.parent
        raise IRError("unbound %r" % (n,))

    def set(self, n, v):
        e = self
        while e is not None:
            if n in e.local:
                e.local[n] = v
                return
            e = e.parent
        raise IRError("unbound %r" % (n,))


def interleavings(counts, limit, rng):
    """All orderings of task ids where task i appears counts[i] times."""
    total = math.factorial(sum(counts))
    for c in counts:
        total //= math.factorial(c)
    if total <= limit:
        out = []

        def rec(rem, acc):
            if not any(rem):
                out.append(tuple(acc))
                return
            for i in range(len(rem)):
                if rem[i]:
                    rem[i] -= 1
                    acc.append(i)
                    rec(rem, acc)
                    acc.pop()
                    rem[i] += 1
        rec(list(counts), [])
        return out, True
    out = set()
    for perm in itertools.permutations(range(len(counts))):
        out.add(tuple(i for i in perm for _ in range(counts[i])))
    base = [i for i, c in enumerate(counts) for _ in range(c)]
    tries = 0
    while len(out) < limit and tries < limit * 4:
        rng.shuffle(base)
        out.add(tuple(base))
        tries += 1
    return sorted(out), False


class Alt(object):
    def __init__(self, prog, limit=500, seed=0):
        self.prog = prog
        self.funcs = {f["name"]: f for f in prog["funcs"]}
        self.files = list(WORLD_FILES)
        self.clock = WORLD_CLOCK
        self.net = []
        self.out = []
        self.limit = limit
        self.rng = random.Random(seed)
        self.pars = []             # (exhaustive, schedule count) per par executed
        self.fuel = 400000

    # paths --------------------------------------------------------------
    def path(self, env, p):
        if p[0] == "var":
            return (p[1],)
        base = self.path(env, p[1])
        if p[0] == "fld":
            return base + (p[2],)
        arr = self.read(env, base)
        i = self.ev(env, p[2])
        if not isinstance(arr, list):
            raise IRError("index of non-array")
        if i < 0 or i >= len(arr):
            raise Trap("memory", "bounds")
        return base + (i,)

    def read(self, env, path):
        v = env.get(path[0])
        for s in path[1:]:
            v = v[s]
        return v

    def write(self, env, path, val):
        if len(path) == 1:
            env.set(path[0], val)
            return
        v = env.get(path[0])
        for s in path[1:-1]:
            v = v[s]
        v[path[-1]] = val

    # expressions --------------------------------------------------------
    def ev(self, env, e):
        t = e[0]
        if t in ("int", "bool"):
            return e[1]
        if t in ("var", "idx", "fld"):
            v = self.read(env, self.path(env, e))
            if isinstance(v, (list, dict, tuple)):
                raise IRError("aggregate used as a value")
            return v
        if t == "len":
            return len(self.read(env, self.path(env, e[1])))
        if t == "not":
            return not self.ev(env, e[1])
        if t == "bin":
            op = e[1]
            x = self.ev(env, e[2])
            if op == "&&":
                return bool(x) and bool(self.ev(env, e[3]))
            if op == "||":
                return bool(x) or bool(self.ev(env, e[3]))
            y = self.ev(env, e[3])
            if op in "+-*":
                r = {"+": x + y, "-": x - y, "*": x * y}[op]
                if r > I32_MAX or r < I32_MIN:
                    raise Trap("memory", "overflow")
                return r
            return {"<": x < y, "<=": x <= y, ">": x > y, ">=": x >= y,
                    "==": x == y, "!=": x != y}[op]
        if t == "callx":
            return self.call(env, e[1], e[2])
        if t == "effx":
            return self.eff(env, e[1], e[2], [self.ev(env, a) for a in e[3]])
        raise IRError("bad expr")

    def eff(self, env, op, capname, args):
        if capname is None:
            raise Trap("authority", "ambient")
        kind = env.get(capname)[1]
        if op not in CAP_ALLOWS[kind]:
            raise Trap("authority", "attenuation")
        if op == "clock_now":
            self.clock += 1
            return self.clock - 1
        if op == "net_send":
            self.net.append(args[0])
            return None
        if args[0] < 0 or args[0] > 3:
            raise Trap("memory", "bounds")
        if op == "fs_read":
            return self.files[args[0]]
        self.files[args[0]] = args[1]
        return None

    def call(self, env, name, args):
        f = self.funcs[name]
        callee = Env()
        outs, ins = [], []
        for p, a in zip(f["params"], args):
            m = p["mode"]
            if m == "val":
                callee.local[p["name"]] = self.ev(env, a)
            elif m == "cap":
                c = env.get(a[1])
                callee.local[p["name"]] = ("cap", "fs_ro") if a[0] == "ro" else c
            else:
                path = self.path(env, a)
                callee.local[p["name"]] = copy.deepcopy(self.read(env, path))
                (outs if m == "inout" else ins).append((p["name"], path))

        def overlap(p, q):
            n = min(len(p), len(q))
            return p[:n] == q[:n]
        for i in range(len(outs)):
            for j in range(i + 1, len(outs)):
                if overlap(outs[i][1], outs[j][1]):
                    raise Trap("memory", "alias")
            for _n, q in ins:
                if overlap(outs[i][1], q):
                    raise Trap("memory", "alias")
        rv = None
        try:
            self.block(callee, f["body"])
        except Return as r:
            rv = r.v
        for pname, path in outs:
            self.write(env, path, callee.local[pname])
        return rv

    # statements ---------------------------------------------------------
    def block(self, env, ss):
        for s in ss:
            self.stmt(env, s)

    def stmt(self, env, s):
        self.fuel -= 1
        if self.fuel < 0:
            raise IRError("out of fuel")
        t = s[0]
        if t == "let":
            env.local[s[1]] = self.ev(env, s[3])
        elif t == "letarr":
            env.local[s[1]] = [self.ev(env, s[3])] * s[2]
        elif t == "letrec":
            d = {}
            for fname, ftype in self.prog["records"][s[2]]:
                v = self.ev(env, s[3][fname])
                d[fname] = [v] * ftype[1] if isinstance(ftype, list) else v
            env.local[s[1]] = d
        elif t == "set":
            v = self.ev(env, s[2])
            self.write(env, self.path(env, s[1]), v)
        elif t == "if":
            self.block(env, s[2] if self.ev(env, s[1]) else s[3])
        elif t == "for":
            lo = self.ev(env, s[2])
            hi = self.ev(env, s[3])
            i = lo
            while i < hi:
                env.local[s[1]] = i
                self.block(env, s[4])
                i += 1
        elif t == "call":
            self.call(env, s[1], s[2])
        elif t == "ret":
            raise Return(None if s[1] is None else self.ev(env, s[1]))
        elif t == "print":
            self.out.append(str(int(self.ev(env, s[1]))))
        elif t == "eff":
            self.eff(env, s[1], s[2], [self.ev(env, a) for a in s[3]])
        elif t == "letcap":
            env.get(s[2][1])
            env.local[s[1]] = ("cap", "fs_ro")
        elif t == "par":
            self.par(env, s)
        else:
            raise IRError("bad stmt")

    def par(self, env, s):
        _, dest, k, n, body, result = s
        counts = [len(body) + 1] * n
        scheds, exhaustive = interleavings(counts, self.limit, self.rng)
        self.pars.append((exhaustive, len(scheds)))
        snap = (copy.deepcopy(env.local), list(self.files), self.clock, list(self.net))
        sigs = set()
        last = None
        for sch in scheds:
            env.local = copy.deepcopy(snap[0])
            self.files, self.clock, self.net = list(snap[1]), snap[2], list(snap[3])
            tenvs = []
            for t in range(n):
                te = Env(env)
                te.local[k] = t
                tenvs.append(te)
            pcs = [0] * n
            results = [None] * n
            trap = None
            for tid in sch:
                try:
                    if pcs[tid] < len(body):
                        self.stmt(tenvs[tid], body[pcs[tid]])
                    else:
                        results[tid] = self.ev(tenvs[tid], result)
                except Trap as tr:
                    trap = (tr.cls, tr.kind)
                    break
                pcs[tid] += 1
            if trap is None:
                sig = repr((sorted(env.local.items(), key=lambda kv: kv[0]),
                            self.files, self.clock, self.net, results))
            else:
                sig = repr(("trap",))
            sigs.add(sig)
            last = (results, trap)
            if len(sigs) > 1:
                raise Trap("race", "divergence")
        results, trap = last
        if trap is not None:
            raise Trap(*trap)
        arr = env.get(dest)
        for t in range(n):
            if t >= len(arr):
                raise Trap("memory", "bounds")
            arr[t] = results[t]


def run(prog, inputs, limit=500, seed=0):
    m = Alt(prog, limit, seed)
    env = Env()
    it = iter(inputs)
    for p in m.funcs["main"]["params"]:
        if p["mode"] == "cap":
            env.local[p["name"]] = ("cap", p["type"][1])
        else:
            env.local[p["name"]] = next(it)
    viol = []
    try:
        m.block(env, m.funcs["main"]["body"])
    except Return:
        pass
    except Trap as t:
        viol = [[t.cls, t.kind]]
    return {"out": "".join(x + "\n" for x in m.out), "viol": viol, "pars": m.pars}
