"""Syntactic facts about an IR program that the printers use to PREDICT how a
host toolchain will react.  Predictions are recorded next to each emitted
program and compared with what the toolchain actually did by stage0; they
never feed the gates.
"""
from ..ir import CAP_ALLOWS, funcs_by_name, place_root


def _static_path(p):
    """Root plus field names up to the first index: what a borrow checker
    that treats an array as one place can distinguish."""
    steps = []
    while p[0] != "var":
        steps.append(p)
        p = p[1]
    out = [p[1]]
    for s in reversed(steps):
        if s[0] == "idx":
            break
        out.append(s[2])
    return tuple(out)


def _overlap(p, q):
    n = min(len(p), len(q))
    return p[:n] == q[:n]


def walk_stmts(ss, fn):
    """Yield every statement, depth first, with a flag: inside a par body."""
    def rec(ss, inpar):
        for s in ss:
            yield s, inpar
            if s[0] == "if":
                for x in rec(s[2], inpar):
                    yield x
                for x in rec(s[3], inpar):
                    yield x
            elif s[0] == "for":
                for x in rec(s[4], inpar):
                    yield x
            elif s[0] == "par":
                for x in rec(s[4], True):
                    yield x
    return rec(ss, False)


def exprs_of(s):
    """Direct sub-expressions of a statement (not of nested statements)."""
    t = s[0]
    if t in ("let", "letarr"):
        return [s[3]]
    if t == "letrec":
        return list(s[3].values())
    if t == "set":
        return [s[1], s[2]]
    if t == "if":
        return [s[1]]
    if t == "for":
        return [s[2], s[3]]
    if t == "call":
        return [["callx", s[1], s[2]]]
    if t in ("ret", "print"):
        return [] if s[1] is None else [s[1]]
    if t == "eff":
        return [["effx", s[1], s[2], s[3]]]
    if t == "par":
        return [s[5]]
    return []


def walk_expr(e):
    yield e
    t = e[0]
    if t in ("idx",):
        for x in walk_expr(e[1]):
            yield x
        for x in walk_expr(e[2]):
            yield x
    elif t in ("fld", "len", "not"):
        for x in walk_expr(e[1]):
            yield x
    elif t == "bin":
        for x in walk_expr(e[2]):
            yield x
        for x in walk_expr(e[3]):
            yield x
    elif t == "callx":
        for a in e[2]:
            if a[0] not in ("cap", "ro"):
                for x in walk_expr(a):
                    yield x
    elif t == "effx":
        for a in e[3]:
            for x in walk_expr(a):
                yield x


def facts(prog):
    fs = funcs_by_name(prog)
    out = {"borrow_conflict": False, "par_outer_write": False,
           "par_nonsync_cap": False, "static_authority": False}
    for f in prog["funcs"]:
        capkind = {p["name"]: p["type"][1] for p in f["params"] if p["mode"] == "cap"}
        for s, _ in walk_stmts(f["body"], f):
            if s[0] == "letcap":
                capkind[s[1]] = "fs_ro"

        def scan_expr(e, inpar, local):
            for x in walk_expr(e):
                if x[0] == "effx":
                    op, c = x[1], x[2]
                    if c is None or op not in CAP_ALLOWS[capkind[c]]:
                        out["static_authority"] = True
                    elif inpar and capkind[c] != "fs_ro":
                        out["par_nonsync_cap"] = True
                elif x[0] == "callx":
                    places = []
                    for p, a in zip(fs[x[1]]["params"], x[2]):
                        if p["mode"] in ("inout", "ro"):
                            places.append((p["mode"], _static_path(a), place_root(a)))
                        elif p["mode"] == "cap":
                            # a capability of the wrong kind forwarded to a callee
                            got = "fs_ro" if a[0] == "ro" else capkind[a[1]]
                            if got != p["type"][1]:
                                out["static_authority"] = True
                            if inpar and (a[0] == "ro" or capkind[a[1]] != "fs_ro"):
                                out["par_nonsync_cap"] = True
                    for i in range(len(places)):
                        for j in range(i + 1, len(places)):
                            if "inout" in (places[i][0], places[j][0]) and \
                                    _overlap(places[i][1], places[j][1]):
                                out["borrow_conflict"] = True
                        if inpar and places[i][0] == "inout" and places[i][2] not in local:
                            out["par_outer_write"] = True

        def scan(ss, inpar, local):
            for s in ss:
                t = s[0]
                if t in ("let", "letarr", "letrec", "letcap"):
                    local = local | {s[1]}
                for e in ([] if t == "par" else exprs_of(s)):
                    scan_expr(e, inpar, local)
                if t == "set" and inpar and place_root(s[1]) not in local:
                    out["par_outer_write"] = True
                if t == "if":
                    scan(s[2], inpar, local)
                    scan(s[3], inpar, local)
                elif t == "for":
                    scan(s[4], inpar, local | {s[1]})
                elif t == "par":
                    scan(s[4], True, frozenset([s[2]]))
                    # the result expression sees the body's top-level locals
                    loc = frozenset([s[2]]) | {x[1] for x in s[4]
                                               if x[0] in ("let", "letarr", "letrec", "letcap")}
                    scan_expr(s[5], True, loc)
        scan(f["body"], False, frozenset())
    return out
