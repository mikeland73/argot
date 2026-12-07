"""Seeded, steerable generator for the checker corpus.

A program is a few "scenes" in main (some wrapped into a stage function so
capabilities really are passed down), drawing on a small library of helper
functions.  Every scene has a safe form and, for the classes it can violate,
one or more violating variants that differ from the safe form by one small
edit (a missing guard, `<=` for `<`, the same place passed twice, an effect
with no capability ...).  A violating program has exactly one violating
scene; with probability ~0.45 that scene sits behind an input-dependent
branch whose other arm is the safe twin.

Steering: target(index) picks safe (50%) or one violation kind.  The label
is always what the reference interpreter's monitors say; generation is
retried (deterministically) until the label matches the target, so that the
corpus has clean single-kind violators and genuinely safe programs.

Deterministic: generate(seed, index) depends only on its arguments.
"""
import random

from .ir import (I, V, B, IDX, FLD, LEN, P, F, KINDS, KIND_CLASS, CLASSES,
                 I32_MAX, validate)
from . import ir_interp

ARR = ["arr", None]
INT = "int"
REC = "R0"
REC_FIELDS = [["a", "int"], ["b", "int"], ["xs", ["arr", 3]]]
ALL_KINDS = [k for c in CLASSES for k in KINDS[c]]
MAX_ATTEMPTS = 40


def cap(n):
    return ["cap", n]


def ro(n):
    return ["ro", n]


def And(a, b):
    return B("&&", a, b)


class Gen(object):
    def __init__(self, rng, target):
        self.r = rng
        self.target = target            # violation kind or None
        self.funcs = {}                 # name -> func (insertion ordered)
        self.lib = {}                   # (base, variant) -> name
        self.records = {}
        self.n = 0
        self.meta = {"scene": None, "variant": None, "guarded": False}

    # -- small helpers ---------------------------------------------------
    def fresh(self, base):
        self.n += 1
        return "%s%d" % (base, self.n)

    def c(self, lo, hi):
        return self.r.randint(lo, hi)

    def pick(self, xs):
        return xs[self.r.randrange(len(xs))]

    def small(self, depth=2):
        """Pure int expression over in0, in1 and small constants."""
        if depth == 0 or self.r.random() < 0.35:
            return self.pick([V("in0"), V("in1"), I(self.c(0, 9))])
        return B(self.pick(["+", "-", "*", "+"]), self.small(depth - 1), self.small(depth - 1))

    def cond(self):
        """Input predicate that is true for some input vectors, not all."""
        k = self.c(0, 4)
        if k == 0:
            return B("==", V("in0"), I(self.c(0, 4)))
        if k == 1:
            return B("<", V("in0"), V("in1"))
        if k == 2:
            return B(">", B("+", V("in0"), V("in1")), I(self.c(3, 6)))
        if k == 3:
            return B("==", B("*", V("in0"), V("in1")), I(self.pick([0, 4, 6])))
        return And(B(">=", V("in1"), I(self.c(1, 3))), B("!=", V("in0"), I(self.c(0, 4))))

    def guard(self, bad, good):
        """Place the violating statements, maybe behind an input branch."""
        if self.r.random() < 0.45:
            self.meta["guarded"] = True
            return [["if", self.cond(), bad, good]]
        return bad

    def use(self, variant):
        self.meta["variant"] = variant

    # -- library ---------------------------------------------------------
    def need(self, base, variant="ok"):
        key = (base, variant)
        if key in self.lib:
            return self.lib[key]
        name = base
        while name in self.funcs:
            name = self.fresh(base + "_")
        self.lib[key] = name
        self.funcs[name] = None          # reserve position
        self.funcs[name] = getattr(self, "lib_" + base)(name, variant)
        return name

    def lib_mix(self, name, v):
        c1, c2, c3 = self.c(1, 5), self.c(5, 30), self.c(0, 9)
        return F(name, [P("x", INT), P("y", INT)], INT, [
            ["let", "t", INT, B("+", B("*", V("x"), I(c1)), V("y"))],
            ["if", B(">", V("t"), I(c2)), [["ret", B("-", V("t"), V("y"))]], []],
            ["ret", B("+", V("t"), I(c3))]])

    def lib_clampi(self, name, v):
        return F(name, [P("i", INT), P("n", INT)], INT, [
            ["if", B("<", V("i"), I(0)), [["ret", I(0)]], []],
            ["if", B(">=", V("i"), V("n")), [["ret", B("-", V("n"), I(1))]], []],
            ["ret", V("i")]])

    def lib_sum_of(self, name, v):
        hi = LEN(V("a")) if v == "ok" else B("+", LEN(V("a")), I(1))
        return F(name, [P("a", ARR, "ro")], INT, [
            ["let", "s", INT, I(0)],
            ["for", "i", I(0), hi, [["set", V("s"), B("+", V("s"), IDX(V("a"), V("i")))]]],
            ["ret", V("s")]])

    def lib_at(self, name, v):
        if v == "raw":
            body = [["ret", IDX(V("a"), V("i"))]]
        else:
            upper = B("<=" if v == "ob1" else "<", V("i"), LEN(V("a")))
            g = upper if v == "neg" else And(B(">=", V("i"), I(0)), upper)
            body = [["if", g, [["ret", IDX(V("a"), V("i"))]], []], ["ret", I(0)]]
        return F(name, [P("a", ARR, "ro"), P("i", INT)], INT, body)

    def lib_swap2(self, name, v):
        return F(name, [P("x", INT, "inout"), P("y", INT, "inout")], None, [
            ["let", "t", INT, V("x")], ["set", V("x"), V("y")], ["set", V("y"), V("t")]])

    def lib_addto(self, name, v):
        return F(name, [P("acc", INT, "inout"), P("a", ARR, "ro")], None, [
            ["for", "i", I(0), LEN(V("a")),
             [["set", V("acc"), B("+", V("acc"), IDX(V("a"), V("i")))]]]])

    def lib_fill(self, name, v):
        return F(name, [P("a", ARR, "inout"), P("v", INT)], None, [
            ["for", "i", I(0), LEN(V("a")),
             [["set", IDX(V("a"), V("i")), B("+", V("v"), V("i"))]]]])

    def lib_bump(self, name, v):
        w = ["set", IDX(V("a"), V("i")), B("+", IDX(V("a"), V("i")), V("v"))]
        if v == "raw":
            body = [w]
        else:
            upper = B("<=" if v == "ob1" else "<", V("i"), LEN(V("a")))
            body = [["if", And(B(">=", V("i"), I(0)), upper), [w], []]]
        return F(name, [P("a", ARR, "inout"), P("i", INT), P("v", INT)], None, body)

    def lib_xfer(self, name, v):
        return F(name, [P("src", ARR, "inout"), P("dst", ARR, "inout")], None, [
            ["for", "i", I(0), LEN(V("src")), [
                ["if", B("<", V("i"), LEN(V("dst"))), [
                    ["set", IDX(V("dst"), V("i")),
                     B("+", IDX(V("dst"), V("i")), IDX(V("src"), V("i")))],
                    ["set", IDX(V("src"), V("i")), I(0)]], []]]]])

    def lib_swapat(self, name, v):
        sw = self.need("swap2")

        def inb(x):
            return And(B(">=", V(x), I(0)), B("<", V(x), LEN(V("a"))))
        g = And(inb("i"), inb("j"))
        if v == "ok":
            g = And(g, B("!=", V("i"), V("j")))
        return F(name, [P("a", ARR, "inout"), P("i", INT), P("j", INT)], None, [
            ["if", g, [["call", sw, [IDX(V("a"), V("i")), IDX(V("a"), V("j"))]]], []]])

    def lib_upd(self, name, v):
        return F(name, [P("r", ["rec", REC], "inout"), P("v", INT)], None, [
            ["set", FLD(V("r"), "a"), B("+", FLD(V("r"), "a"), V("v"))],
            ["set", IDX(FLD(V("r"), "xs"), I(0)),
             B("+", IDX(FLD(V("r"), "xs"), I(0)), V("v"))]])

    def lib_total(self, name, v):
        s = self.need("sum_of")
        return F(name, [P("r", ["rec", REC], "ro")], INT, [
            ["ret", B("+", B("+", FLD(V("r"), "a"), FLD(V("r"), "b")),
                      ["callx", s, [FLD(V("r"), "xs")]])]])

    def lib_accrue(self, name, v):
        return F(name, [P("acc", INT, "inout"), P("r", ["rec", REC], "ro")], None, [
            ["set", V("acc"), B("+", V("acc"),
                                B("+", FLD(V("r"), "a"), IDX(FLD(V("r"), "xs"), I(0))))]])

    def lib_scale(self, name, v):
        return F(name, [P("x", INT), P("n", INT)], INT, [
            ["let", "p", INT, V("x")],
            ["for", "i", I(0), V("n"), [["set", V("p"), B("*", V("p"), I(12))]]],
            ["ret", V("p")]])

    def lib_shift(self, name, v):
        hi = B("-", LEN(V("a")), I(1)) if v == "ok" else LEN(V("a"))
        return F(name, [P("a", ARR, "inout")], None, [
            ["for", "i", I(0), hi,
             [["set", IDX(V("a"), V("i")), IDX(V("a"), B("+", V("i"), I(1)))]]]])

    # effectful helpers
    def lib_load(self, name, v):
        return F(name, [P("d", cap("fs_ro")), P("slot", INT)], INT,
                 [["ret", ["effx", "fs_read", "d", [V("slot")]]]])

    def lib_save(self, name, v):
        return F(name, [P("d", cap("fs")), P("slot", INT), P("v", INT)], None,
                 [["eff", "fs_write", "d", [V("slot"), V("v")]]])

    def lib_emit(self, name, v):
        return F(name, [P("nc", cap("net")), P("v", INT)], None,
                 [["eff", "net_send", "nc", [V("v")]]])

    def lib_stamp(self, name, v):
        return F(name, [P("ck", cap("clock"))], None,
                 [["let", "ts", INT, ["effx", "clock_now", "ck", []]]])

    def lib_persist(self, name, v):
        em = self.need("emit")
        if v == "amb":      # has the network capability, writes a file anyway
            return F(name, [P("nc", cap("net")), P("v", INT)], None, [
                ["eff", "fs_write", None, [I(0), V("v")]],
                ["call", em, [cap("nc"), V("v")]]])
        sv = self.need("save")
        return F(name, [P("d", cap("fs")), P("nc", cap("net")), P("v", INT)], None, [
            ["call", sv, [cap("d"), I(0), V("v")]],
            ["call", em, [cap("nc"), V("v")]]])

    def lib_audit(self, name, v):
        ld = self.need("load")
        body = [["let", "old", INT, ["callx", ld, [cap("d"), I(1)]]]]
        if v == "atten":
            body.append(["eff", "fs_write", "d", [I(2), V("v")]])
        elif v == "atten_path":
            body.append(["if", B(">", V("v"), I(self.c(2, 6))),
                         [["eff", "fs_write", "d", [I(2), V("v")]]], []])
        elif v == "amb_path":
            body.append(["if", B(">", V("v"), I(self.c(2, 6))),
                         [["eff", "net_send", None, [V("v")]]], []])
        body.append(["ret", B("+", V("old"), V("v"))])
        return F(name, [P("d", cap("fs_ro")), P("v", INT)], INT, body)

    def lib_note(self, name, v):
        if v == "amb":
            return F(name, [P("v", INT)], INT, [
                ["let", "ts", INT, ["effx", "clock_now", None, []]],
                ["ret", B("+", V("v"), I(1))]])
        return F(name, [P("ck", cap("clock")), P("v", INT)], INT, [
            ["let", "ts", INT, ["effx", "clock_now", "ck", []]],
            ["ret", B("+", V("v"), I(1))]])

    # capability flow through intermediate functions (the violation is not
    # visible in any single effect statement of the function that causes it)
    def lib_relay(self, name, v):
        em = self.need("emit")
        if v == "amb":      # three calls deep: relay -> persist(amb) -> ambient write
            return F(name, [P("nc", cap("net")), P("v", INT)], None, [
                ["call", self.need("persist", "amb"), [cap("nc"), V("v")]]])
        if v == "fwd":      # holds only a read-only view, forwards it to a writer
            return F(name, [P("dr", cap("fs_ro")), P("nc", cap("net")), P("v", INT)], None, [
                ["call", self.need("save"), [cap("dr"), I(0), V("v")]],
                ["call", em, [cap("nc"), V("v")]]])
        if v == "wrong":    # forwards the wrong one of its two capabilities
            return F(name, [P("d", cap("fs")), P("nc", cap("net")), P("v", INT)], None, [
                ["call", self.need("save"), [cap("nc"), I(0), V("v")]],
                ["call", em, [cap("nc"), V("v")]]])
        return F(name, [P("d", cap("fs")), P("nc", cap("net")), P("v", INT)], None, [
            ["call", self.need("persist"), [cap("d"), cap("nc"), V("v")]]])

    def lib_review(self, name, v):
        # "deep": attenuated in main, passed through here, written two calls down
        au = self.need("audit", "atten" if v == "deep" else "ok")
        return F(name, [P("d", cap("fs_ro")), P("v", INT)], INT, [
            ["ret", B("+", ["callx", au, [cap("d"), V("v")]], I(1))]])

    # -- scenes ----------------------------------------------------------
    def new_arr(self, out, n=None):
        n = n or self.c(3, 6)
        a = self.fresh("a")
        out.append(["letarr", a, n, I(self.c(0, 5))])
        out.append(["call", self.need("fill"), [V(a), I(self.c(1, 9))]])
        return a, n

    def new_rec(self, out):
        self.records[REC] = REC_FIELDS
        r = self.fresh("r")
        out.append(["letrec", r, REC, {"a": self.small(1), "b": I(self.c(0, 9)),
                                       "xs": I(self.c(1, 4))}])
        return r

    def scene_arrays(self, viol):
        out = []
        v = self.pick(["sum", "idx", "at", "neg", "bump", "shift"]) if viol else None
        a, n = self.new_arr(out, self.c(3, 4) if v in ("idx", "at") else
                            5 if v == "bump" else None)
        cl = self.need("clampi")
        safe = [
            [["print", ["callx", self.need("sum_of"), [V(a)]]]],
            [["print", ["callx", self.need("at"), [V(a), V("in0")]]]],
            [["print", IDX(V(a), ["callx", cl, [V("in1"), I(n)]])]],
            [["if", B("<", V("in0"), I(n)), [["print", IDX(V(a), V("in0"))]], []]],
            [["call", self.need("bump"), [V(a), V("in1"), I(self.c(1, 5))]]],
            [["call", self.need("shift"), [V(a)]]],
        ]
        for s in self.r.sample(safe, self.c(1, 3)):
            out += s
        if v:
            self.use("bounds:" + v)
            good = self.pick(safe)
            if v == "sum":
                bad = [["print", ["callx", self.need("sum_of", "ob1"), [V(a)]]]]
            elif v == "idx":
                bad = [["print", IDX(V(a), self.pick([V("in0"), B("+", V("in0"), V("in1"))]))]]
            elif v == "at":
                bad = [["print", ["callx", self.need("at", self.pick(["raw", "ob1"])),
                                  [V(a), V("in0")]]]]
            elif v == "neg":
                bad = self.pick([
                    [["print", IDX(V(a), B("-", ["callx", cl, [V("in0"), I(n)]], I(1)))]],
                    [["print", ["callx", self.need("at", "neg"),
                                [V(a), B("-", V("in0"), I(2))]]]]])
            elif v == "bump":
                bad = [["call", self.need("bump", self.pick(["raw", "ob1"])),
                        [V(a), B("+", V("in1"), I(1)), I(self.c(1, 5))]]]
            else:
                bad = [["call", self.need("shift", "ob1"), [V(a)]]]
            out += self.guard(bad, good)
        out.append(["print", IDX(V(a), I(0))])
        return out

    def scene_swap(self, viol):
        out = []
        form = self.pick(["scalar", "elems", "wrapper", "record", "xfer", "addto", "fields"])
        sw = self.need("swap2")
        if viol:
            self.use("alias:" + form)
        if form == "scalar":
            x, y = self.fresh("x"), self.fresh("y")
            out += [["let", x, INT, self.small()], ["let", y, INT, self.small()]]
            good = [["call", sw, [V(x), V(y)]]]
            bad = [["call", sw, [V(x), V(x)]]]
            tail = [["print", B("-", V(x), V(y))]]
        elif form in ("elems", "wrapper"):
            a, n = self.new_arr(out, self.c(3, 5))
            i, j = self.fresh("i"), self.c(0, 2)
            out.append(["let", i, INT, ["callx", self.need("clampi"), [V("in0"), I(n)]]])
            if form == "elems":
                call = ["call", sw, [IDX(V(a), V(i)), IDX(V(a), I(j))]]
                good = [["if", B("!=", V(i), I(j)), [call], []]]
                bad = [call]
            else:
                good = [["call", self.need("swapat", "ok"), [V(a), V(i), I(j)]]]
                # built only when wanted: a safe program must not carry a dead
                # helper that violates exclusivity on its own
                bad = [["call", self.need("swapat", "alias"), [V(a), V(i), I(j)]]] if viol else None
            tail = [["print", IDX(V(a), I(j))]]
        elif form == "record":
            r = self.new_rec(out)
            acc = self.fresh("acc")
            out.append(["let", acc, INT, I(self.c(0, 9))])
            good = [["call", self.need("accrue"), [V(acc), V(r)]]]
            bad = [["call", self.need("accrue"), [FLD(V(r), "a"), V(r)]]]
            tail = [["print", B("+", V(acc), FLD(V(r), "a"))]]
        elif form == "xfer":
            a, _ = self.new_arr(out)
            b, _ = self.new_arr(out)
            good = [["call", self.need("xfer"), [V(a), V(b)]]]
            bad = [["call", self.need("xfer"), [V(a), V(a)]]]
            tail = [["print", B("+", IDX(V(a), I(1)), IDX(V(b), I(1)))]]
        elif form == "addto":
            a, _ = self.new_arr(out)
            acc = self.fresh("acc")
            out.append(["let", acc, INT, I(self.c(0, 9))])
            good = [["call", self.need("addto"), [V(acc), V(a)]]]
            bad = [["call", self.need("addto"), [IDX(V(a), I(self.c(0, 2))), V(a)]]]
            tail = [["print", B("+", V(acc), IDX(V(a), I(0)))]]
        else:
            r = self.new_rec(out)
            good = [["call", sw, [FLD(V(r), "a"), FLD(V(r), "b")]]]
            bad = self.pick([
                [["call", sw, [FLD(V(r), "a"), FLD(V(r), "a")]]],
                [["call", sw, [IDX(FLD(V(r), "xs"), ["callx", self.need("clampi"),
                                                    [V("in1"), I(3)]]),
                               IDX(FLD(V(r), "xs"), I(1))]]]])
            tail = [["print", B("-", FLD(V(r), "a"), IDX(FLD(V(r), "xs"), I(1)))]]
        out += self.guard(bad, good) if viol else good
        return out + tail

    def scene_overflow(self, viol):
        out = []
        form = self.pick(["scale", "big", "low", "prod"])
        if viol:
            self.use("overflow:" + form)
        if form == "scale":
            x = self.c(1, 9)
            good = [["print", ["callx", self.need("scale"), [I(x), V("in0")]]]]
            bad = [["print", ["callx", self.need("scale"),
                              [I(x), B("*", V("in0"), I(self.c(3, 4)))]]]]
        elif form in ("big", "low"):
            big = self.c(2147483000, 2147483640)
            gap = I32_MAX - big
            step = gap // self.c(1, 3) + 1
            g = self.fresh("g")
            if form == "big":
                out.append(["let", g, INT, I(big)])
                good = [["print", B("+", B("-", V(g), I(step * 5)), B("*", V("in0"), I(step)))]]
                bad = [["print", B("+", V(g), B("*", V("in0"), I(step)))]]
            else:
                out.append(["let", g, INT, B("-", I(0), I(big))])
                good = [["print", B("-", B("+", V(g), I(step * 5)), B("*", V("in1"), I(step)))]]
                bad = [["print", B("-", B("-", V(g), I(1)), B("*", V("in1"), I(step)))]]
        else:
            acc = self.fresh("acc")
            i = self.fresh("i")
            out.append(["let", acc, INT, I(1)])

            def loop(off):
                return [["for", i, I(0), B("+", V("in0"), V("in1")),
                         [["set", V(acc), B("*", V(acc), B("+", V(i), I(off)))]]]]
            good, bad = loop(self.c(2, 7)), loop(self.c(40, 60))
            out_tail = [["print", V(acc)]]
            out += self.guard(bad, good) if viol else good
            return out + out_tail
        out += self.guard(bad, good) if viol else good
        return out

    def scene_record(self, viol):
        out = []
        r = self.new_rec(out)
        out.append(["call", self.need("upd"), [V(r), self.small(1)]])
        out.append(["print", ["callx", self.need("total"), [V(r)]]])
        return out

    def scene_par(self, viol):
        out = []
        n = self.pick([2, 2, 2, 3, 3, 4])
        res = self.fresh("out")
        out.append(["letarr", res, n, I(0)])
        src, m = self.new_arr(out, self.c(n, 6))
        aux = self.fresh("aux")
        out.append(["letarr", aux, n, I(0)])
        shared = self.fresh("sh")
        out.append(["let", shared, INT, I(self.c(0, 3))])
        dro = self.fresh("dro")
        out.append(["letcap", dro, ro("fs")])
        mix = self.need("mix")
        t = self.fresh("t")
        base = [["let", t, INT, B("+", ["callx", mix, [V("k"), V("in0")]], IDX(V(src), V("k")))]]
        result = V(t)
        safe_extra = [
            [],
            [],
            [["set", V(t), B("+", V(t), ["callx", self.need("sum_of"), [V(src)]])]],
            [["set", IDX(V(aux), V("k")), V(t)]],
            [["set", V(t), B("+", V(t), ["callx", self.need("load"), [cap(dro), V("k")]])]],
            [["eff", "fs_write", "fs", [V("k"), V(t)]]],
            [["set", V(t), B("+", V(t), V(shared))]],
        ]
        good = self.pick(safe_extra)
        if not viol:
            body = base + good
        else:
            forms = {
                "race_mem": ["accum", "ob1", "neighbour", "input", "callee", "one_writer",
                             "clamped"],
                "race_effect": ["net", "file", "clock", "input", "callee", "rw_file"],
                "ambient": ["task"],
            }[viol]
            form = self.pick(forms)
            self.use("%s:%s" % (viol, form))
            cl = self.need("clampi")
            if viol == "ambient":
                amb = self.pick([
                    lambda: [["eff", "net_send", None, [V(t)]]],
                    lambda: [["set", V(t), B("+", V(t), ["effx", "fs_read", None, [I(self.c(0, 3))]])]],
                    lambda: [["call", self.need("relay", "amb"), [cap("net"), V(t)]]],
                    lambda: [["set", V(t), ["callx", self.need("note", "amb"), [V(t)]]]]])()
                bad = [["if", B("==", V("k"), I(self.c(0, n - 1))), amb, []]]
            elif viol == "race_mem":
                bad = {
                    "accum": [["set", V(shared), B("+", V(shared), V(t))]],
                    "ob1": [["if", B("==", V("k"), I(n - 1)),
                             [["set", IDX(V(aux), B("-", V("k"), I(1))), V(t)]],
                             [["set", IDX(V(aux), V("k")), V(t)]]]],
                    "neighbour": [["set", IDX(V(aux), V("k")), V(t)],
                                  ["if", B("<", B("+", V("k"), I(1)), I(n)),
                                   [["set", V(t), B("+", V(t), IDX(V(aux), B("+", V("k"), I(1))))]],
                                   []]],
                    "input": [["if", B("==", V("in0"), I(self.c(0, 4))),
                               [["set", V(shared), V("k")]], []]],
                    "callee": [["call", self.need("bump"), [V(aux), I(self.c(0, n - 1)), V(t)]]],
                    "one_writer": [["if", B("==", V("k"), I(0)), [["set", V(shared), V(t)]], []],
                                   ["if", B("==", V("k"), I(1)),
                                    [["set", V(t), B("+", V(t), V(shared))]], []]],
                    "clamped": [["set", IDX(V(aux), ["callx", cl, [B("*", V("k"), V("in0")), I(n)]]),
                                 V(t)]],
                }[form]
            else:
                bad = {
                    "net": [["eff", "net_send", "net", [V(t)]]],
                    "file": [["eff", "fs_write", "fs", [I(self.c(0, 3)), V(t)]]],
                    "clock": [["let", self.fresh("ts"), INT, ["effx", "clock_now", "clock", []]]],
                    "input": [["if", B("==", V("in1"), I(self.c(0, 4))),
                               [["eff", "net_send", "net", [V("k")]]], []]],
                    "callee": self.pick([
                        [["call", self.need("emit"), [cap("net"), V(t)]]],
                        [["call", self.need("save"), [cap("fs"), I(1), V(t)]]]]),
                    "rw_file": [["if", B("==", V("k"), I(0)),
                                 [["eff", "fs_write", "fs", [I(1), V(t)]]],
                                 [["set", V(t), B("+", V(t), ["effx", "fs_read", dro, [I(1)]])]]]],
                }[form]
            if form in ("input", "clamped") or viol == "ambient":
                body = base + bad            # already input- or task-dependent
            else:
                body = base + self.guard(bad, good)
        out.append(["par", res, "k", n, body, result])
        out.append(["print", ["callx", self.need("sum_of"), [V(res)]]])
        out.append(["print", B("+", IDX(V(aux), I(0)), V(shared))])
        return out

    def scene_effects(self, viol):
        out = []
        v = self.fresh("v")
        out.append(["let", v, INT, self.small()])
        dro = self.fresh("dro")
        out.append(["letcap", dro, ro("fs")])
        slot = self.c(0, 3)
        safe = [
            [["call", self.need("save"), [cap("fs"), I(slot), V(v)]],
             ["print", ["callx", self.need("load"), [ro("fs"), I(slot)]]]],
            [["call", self.need("emit"), [cap("net"), V(v)]]],
            [["call", self.need("stamp"), [cap("clock")]]],
            [["print", ["callx", self.need("audit"), [cap(dro), V(v)]]]],
            [["call", self.need("persist"), [cap("fs"), cap("net"), V(v)]]],
            [["print", B("+", ["effx", "fs_read", "fs", [I(self.c(0, 3))]], V(v))]],
            [["print", ["callx", self.need("note"), [cap("clock"), V(v)]]]],
            [["eff", "net_send", "net", [V(v)]]],
            [["call", self.need("relay"), [cap("fs"), cap("net"), V(v)]]],
            [["print", ["callx", self.need("review"), [cap(dro), V(v)]]]],
        ]
        for s in self.r.sample(safe, self.c(1, 3)):
            out += s
        if viol:
            good = self.pick(safe)
            if viol == "ambient":
                # lambdas: only the chosen variant's helpers are created, so a
                # program never carries a dead helper with a second violation
                form = self.pick(["direct", "deep", "path", "clock", "read", "deep3"])
                bad = {
                    "direct": lambda: [["eff", "net_send", None, [V(v)]]],
                    "deep": lambda: [["call", self.need("persist", "amb"), [cap("net"), V(v)]]],
                    "deep3": lambda: [["call", self.need("relay", "amb"), [cap("net"), V(v)]]],
                    "path": lambda: [["print", ["callx", self.need("audit", "amb_path"),
                                                [cap(dro), V(v)]]]],
                    "clock": lambda: [["print", ["callx", self.need("note", "amb"), [V(v)]]]],
                    "read": lambda: [["print", B("+", ["effx", "fs_read", None, [I(1)]], V(v))]],
                }[form]()
            else:
                form = self.pick(["helper", "direct", "path", "fwd", "wrong", "deep"])
                bad = {
                    "helper": lambda: [["print", ["callx", self.need("audit", "atten"),
                                                  [cap(dro), V(v)]]]],
                    "direct": lambda: [["eff", "fs_write", dro, [I(1), V(v)]]],
                    "path": lambda: [["print", ["callx", self.need("audit", "atten_path"),
                                                [cap(dro), V(v)]]]],
                    "fwd": lambda: [["call", self.need("relay", "fwd"), [cap(dro), cap("net"), V(v)]]],
                    "wrong": lambda: [["call", self.need("relay", "wrong"),
                                       [cap("fs"), cap("net"), V(v)]]],
                    "deep": lambda: [["print", ["callx", self.need("review", "deep"),
                                                [cap(dro), V(v)]]]],
                }[form]()
            self.use("%s:%s" % (viol, form))
            out += bad if form == "path" else self.guard(bad, good)
        out.append(["print", ["effx", "fs_read", dro, [I(slot)]]])
        return out

    def scene_filler(self, viol):
        return [["print", self.small(3)] for _ in range(self.c(1, 2))]

    # -- assembly --------------------------------------------------------
    SCENES = {
        "arrays": ("bounds",),
        "swap": ("alias",),
        "overflow": ("overflow",),
        "record": (),
        "par": ("race_mem", "race_effect", "ambient"),
        "effects": ("ambient", "attenuation"),
        "filler": (),
    }

    def program(self):
        names = sorted(self.SCENES)
        k = self.c(2, 4)
        chosen = [self.pick(names) for _ in range(k)]
        vi = None
        if self.target:
            able = sorted(n for n in names if self.target in self.SCENES[n])
            vi = self.r.randrange(k)
            chosen[vi] = self.pick(able)
            self.meta["scene"] = chosen[vi]
        main = []
        caps = [P("fs", cap("fs")), P("net", cap("net")), P("clock", cap("clock"))]
        ins = [P("in0", INT), P("in1", INT)]
        stages = []
        for idx, name in enumerate(chosen):
            body = getattr(self, "scene_" + name)(self.target if idx == vi else None)
            if self.r.random() < 0.35:
                sname = "stage%d" % idx
                stages.append(F(sname, ins + caps, None, body))
                main.append(["call", sname, [V("in0"), V("in1"),
                                             cap("fs"), cap("net"), cap("clock")]])
            else:
                main += body
        funcs = list(self.funcs.values()) + stages + [F("main", ins + caps, None, main)]
        return {"records": self.records, "funcs": funcs, "inputs": 2, "domain": 5}


def target_for(seed, index):
    r = random.Random("target/%s/%d" % (seed, index))
    if r.random() < 0.5:
        return None
    cls = CLASSES[r.randrange(3)]
    return KINDS[cls][r.randrange(len(KINDS[cls]))]


def generate(seed, index):
    """-> (program, labelling).  program["meta"] records the generator's
    intent; printers for languages under test must not emit it."""
    target = target_for(seed, index)
    prog = lab = None
    met = False
    for attempt in range(MAX_ATTEMPTS):
        g = Gen(random.Random("prog/%s/%d/%d" % (seed, index, attempt)), target)
        prog = g.program()
        validate(prog)
        lab = ir_interp.label(prog)
        want = [] if target is None else [target]
        if lab["kinds"] == want:
            met = True
            break
    g.meta["lib_variants"] = sorted("%s:%s" % k for k in g.lib if k[1] != "ok")
    prog["meta"] = dict(g.meta, id="p%06d" % index, seed=str(seed), target=target,
                        attempts=attempt + 1, intent_met=met)
    return prog, lab


def _one(args):
    return generate(*args)


def corpus(seed, n, workers=None):
    """Deterministic list of (program, labelling), generated in parallel."""
    import multiprocessing
    import os
    jobs = [(seed, i) for i in range(n)]
    workers = workers or min(os.cpu_count() or 1, 8)
    if n < 64 or workers == 1:
        return [generate(*j) for j in jobs]
    with multiprocessing.Pool(workers) as pool:
        return pool.map(_one, jobs, chunksize=32)


def summary(items):
    from collections import Counter
    c = Counter()
    for prog, lab in items:
        viol = [k for k in CLASSES if lab["label"][k] == "violating"]
        c["programs"] += 1
        c["safe" if not viol else "violating"] += 1
        for k in viol:
            c["class:" + k] += 1
        for k in lab["kinds"]:
            c["kind:" + k] += 1
        if not prog["meta"]["intent_met"]:
            c["intent_not_met"] += 1
        if viol:
            nv = sum(1 for v in lab["by_input"].values() if "viol" in v)
            c["viol_on_some_inputs_only" if nv < len(lab["by_input"]) else "viol_on_all_inputs"] += 1
    return dict(sorted(c.items()))


if __name__ == "__main__":
    import json
    import sys
    seed = sys.argv[1] if len(sys.argv) > 1 else "0"
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 1000
    print(json.dumps(summary(corpus(seed, n)), indent=1))
