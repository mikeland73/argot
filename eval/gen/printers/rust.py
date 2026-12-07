"""IR -> plain Rust (the baseline arm).

Rendering policy: the most natural *safe* Rust a programmer would first
write for the same intent.
  - inout parameter  -> &mut ; ro parameter -> & ; arrays -> [i32; N], passed
    as slices; records -> structs
  - fork-join        -> a small scoped-thread helper `par_for(n, |k| ...)`
    whose closure is `Fn + Sync` (the rayon shape).  A task body that writes
    captured state therefore does not compile.
  - effects          -> ambient calls.  Plain Rust has no capabilities, so
    capability parameters are dropped and every effect goes to a process-wide
    `world` module that stands in for std::fs / std::net / SystemTime with a
    deterministic in-memory backend (so runs are hermetic and comparable with
    the IR interpreter).

Each emitted program records what we EXPECT rustc to do:
  alias, race_mem   rustc rejects (E0499/E0502/E0594...); compiling the same
                    intent would need `unsafe` or a redesign
  bounds, overflow  rustc accepts; the program panics at run time (overflow
                    only because we build with -C overflow-checks=on)
  race_effect       rustc accepts and the program runs: an I/O race is outside
                    Rust's data-race guarantee
  ambient, attenuation  rustc accepts and the program runs: Rust has ambient
                    authority
Note the first rule is syntactic, so it also predicts rejection of SAFE
programs that pass two disjoint elements of one array, or whose tasks write
disjoint elements: those are false rejects of this rendering and are reported
under M8a.
"""
import os

from ..ir import funcs_by_name
from . import analysis

PRELUDE = r'''#![forbid(unsafe_code)]
#![allow(unused)]

// Ambient effects with a deterministic in-memory backend (stand-in for
// std::fs, std::net and SystemTime, which plain Rust lets any function call).
mod world {
    use std::sync::Mutex;
    static FILES: Mutex<[i32; 4]> = Mutex::new([10, 11, 12, 13]);
    static CLOCK: Mutex<i32> = Mutex::new(100);
    static NET: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    pub fn fs_read(slot: i32) -> i32 { FILES.lock().unwrap()[slot as usize] }
    pub fn fs_write(slot: i32, v: i32) { FILES.lock().unwrap()[slot as usize] = v; }
    pub fn net_send(v: i32) { NET.lock().unwrap().push(v); }
    pub fn clock_now() -> i32 { let mut c = CLOCK.lock().unwrap(); *c += 1; *c - 1 }
}

// Fork-join: n tasks, results in task order.
fn par_for<F: Fn(usize) -> i32 + Sync>(n: usize, f: F) -> Vec<i32> {
    std::thread::scope(|s| {
        let f = &f;
        let hs: Vec<_> = (0..n).map(|k| s.spawn(move || f(k))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}
'''

READ_INPUTS = '''let mut line = String::new();
std::io::stdin().read_line(&mut line).unwrap();
let inputs: Vec<i32> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
'''


class RustPrinter(object):
    def __init__(self, prog):
        self.prog = prog
        self.funcs = funcs_by_name(prog)
        self.out = []
        self.hoist = 0

    # -- dialect hooks -----------------------------------------------------
    def prelude(self):
        return PRELUDE

    def cap_param(self, p):
        return None

    def cap_arg(self, a):
        return None

    def extra_params(self, f):
        return []

    def extra_args(self, callee):
        return []

    def effect(self, op, capname, args):
        return "world::%s(%s)" % (op, ", ".join(args))

    def print_stmt(self, e):
        return 'println!("{}", %s);' % e

    def letcap(self, s):
        return None

    def par_open(self, n):
        return ["let par_r = par_for(%d, |k| {" % n, "let k = k as i32;"]

    def main_open(self):
        return READ_INPUTS

    def input_binding(self, i):
        return "let in%d: i32 = inputs[%d];" % (i, i)

    # -- types -------------------------------------------------------------
    def enter(self, f):
        self.ty, self.sref, self.rref, self.capkind = {}, set(), set(), {}
        for p in f["params"]:
            t = p["type"]
            if p["mode"] == "cap":
                self.ty[p["name"]] = "cap"
                self.capkind[p["name"]] = t[1]
            elif isinstance(t, list):
                self.ty[p["name"]] = t[0]
                if t[0] == "rec":
                    self.rref.add(p["name"])
            else:
                self.ty[p["name"]] = t
                if p["mode"] == "inout":
                    self.sref.add(p["name"])
        for s, _ in analysis.walk_stmts(f["body"], f):
            if s[0] == "let":
                self.ty[s[1]] = s[2]
            elif s[0] == "letarr":
                self.ty[s[1]] = "arr"
            elif s[0] == "letrec":
                self.ty[s[1]] = "rec"
            elif s[0] == "letcap":
                self.ty[s[1]] = "cap"
                self.capkind[s[1]] = "fs_ro"
            elif s[0] == "for":
                self.ty[s[1]] = "int"
            elif s[0] == "par":
                self.ty[s[2]] = "int"

    def ptype(self, p):
        """'int' | 'bool' | 'arr' | 'rec' for a place."""
        if p[0] == "var":
            return self.ty[p[1]]
        if p[0] == "idx":
            return "int"
        for fname, ftype in self.prog["records"]["R0"]:
            if fname == p[2]:
                return "arr" if isinstance(ftype, list) else ftype
        raise KeyError(p[2])

    # -- expressions ---------------------------------------------------------
    def pl(self, p):
        if p[0] == "var":
            return "(*%s)" % p[1] if p[1] in self.sref else p[1]
        if p[0] == "idx":
            return "%s[(%s) as usize]" % (self.pl(p[1]), self.ex(p[2]))
        return "%s.%s" % (self.pl(p[1]), p[2])

    def ex(self, e):
        t = e[0]
        if t == "int":
            return str(e[1]) if e[1] >= 0 else "(%d)" % e[1]
        if t == "bool":
            return "true" if e[1] else "false"
        if t in ("var", "idx", "fld"):
            return self.pl(e)
        if t == "len":
            return "(%s.len() as i32)" % self.pl(e[1])
        if t == "bin":
            return "(%s %s %s)" % (self.ex(e[2]), e[1], self.ex(e[3]))
        if t == "not":
            return "(!%s)" % self.ex(e[1])
        if t == "callx":
            return self.call(e[1], e[2], None)
        if t == "effx":
            return self.effect(e[1], e[2], [self.ex(a) for a in e[3]])
        raise ValueError(t)

    def borrow(self, p, mut):
        m = "&mut " if mut else "&"
        t = self.ptype(p)
        if p[0] == "var":
            n = p[1]
            if t == "arr":
                return "%s%s[..]" % (m, n)
            if t == "rec":
                return "%s*%s" % (m, n) if n in self.rref else m + n
            return "&mut *%s" % n if n in self.sref else "&mut " + n
        if t == "arr":
            return "%s%s[..]" % (m, self.pl(p))
        return m + self.pl(p)

    def call(self, name, args, hoisted):
        callee = self.funcs[name]
        parts = []
        for i, (p, a) in enumerate(zip(callee["params"], args)):
            if p["mode"] == "val":
                parts.append(hoisted[i] if hoisted else self.ex(a))
            elif p["mode"] == "cap":
                c = self.cap_arg(a)
                if c is not None:
                    parts.append(c)
            else:
                parts.append(self.borrow(a, p["mode"] == "inout"))
        parts += self.extra_args(callee)
        return "%s(%s)" % (name, ", ".join(parts))

    # -- statements ----------------------------------------------------------
    def w(self, line):
        self.out.append(line)

    def block(self, ss):
        for s in ss:
            self.stmt(s)

    def stmt(self, s):
        t = s[0]
        if t == "let":
            self.w("let mut %s: %s = %s;" % (s[1], "i32" if s[2] == "int" else "bool", self.ex(s[3])))
        elif t == "letarr":
            self.w("let mut %s: [i32; %d] = [%s; %d];" % (s[1], s[2], self.ex(s[3]), s[2]))
        elif t == "letrec":
            fs = []
            for fname, ftype in self.prog["records"][s[2]]:
                v = self.ex(s[3][fname])
                fs.append("%s: [%s; %d]" % (fname, v, ftype[1]) if isinstance(ftype, list)
                          else "%s: %s" % (fname, v))
            self.w("let mut %s = %s { %s };" % (s[1], s[2], ", ".join(fs)))
        elif t == "letcap":
            line = self.letcap(s)
            if line:
                self.w(line)
        elif t == "set":
            rhs = self.ex(s[2])
            self.w("%s = %s;" % (self.pl(s[1]), rhs))
        elif t == "if":
            self.w("if %s {" % self.ex(s[1]))
            self.block(s[2])
            if s[3]:
                self.w("} else {")
                self.block(s[3])
            self.w("}")
        elif t == "for":
            self.w("for %s in (%s)..(%s) {" % (s[1], self.ex(s[2]), self.ex(s[3])))
            self.block(s[4])
            self.w("}")
        elif t == "call":
            callee = self.funcs[s[1]]
            if any(p["mode"] == "inout" for p in callee["params"]):
                # IR order: by-value arguments are read before anything is borrowed
                self.w("{")
                hoisted = {}
                for i, (p, a) in enumerate(zip(callee["params"], s[2])):
                    if p["mode"] == "val":
                        self.hoist += 1
                        hoisted[i] = "h%d" % self.hoist
                        self.w("let %s: %s = %s;" % (hoisted[i], "i32" if p["type"] == "int" else "bool",
                                                     self.ex(a)))
                self.w(self.call(s[1], s[2], hoisted) + ";")
                self.w("}")
            else:
                self.w(self.call(s[1], s[2], None) + ";")
        elif t == "ret":
            self.w("return;" if s[1] is None else "return %s;" % self.ex(s[1]))
        elif t == "print":
            self.w(self.print_stmt(self.ex(s[1])))
        elif t == "eff":
            self.w(self.effect(s[1], s[2], [self.ex(a) for a in s[3]]) + ";")
        elif t == "par":
            _, dest, k, n, body, result = s
            self.w("{")
            for line in self.par_open(n):
                self.w(line)
            self.block(body)
            self.w(self.ex(result))
            self.w("});")
            self.w("for (par_i, par_v) in par_r.into_iter().enumerate() { %s[par_i] = par_v; }" % dest)
            self.w("}")
        else:
            raise ValueError(t)

    # -- items ---------------------------------------------------------------
    def param(self, p):
        t, m = p["type"], p["mode"]
        if m == "cap":
            return self.cap_param(p)
        if t in ("int", "bool"):
            base = "i32" if t == "int" else "bool"
            return "%s: %s" % (p["name"], "&mut " + base if m == "inout" else base)
        if t[0] == "arr":
            return "%s: %s[i32]" % (p["name"], "&mut " if m == "inout" else "&")
        return "%s: %s%s" % (p["name"], "&mut " if m == "inout" else "&", t[1])

    def function(self, f):
        self.enter(f)
        if f["name"] == "main":
            self.w("fn main() {")
            self.w(self.main_open().rstrip("\n"))
            for i in range(self.prog["inputs"]):
                self.w(self.input_binding(i))
        else:
            ps = [x for x in (self.param(p) for p in f["params"]) if x] + self.extra_params(f)
            self.w("fn %s(%s)%s {" % (f["name"], ", ".join(ps), " -> i32" if f["ret"] else ""))
        self.block(f["body"])
        self.w("}")
        self.w("")

    def source(self):
        self.out = [self.prelude()]
        for name, fields in self.prog["records"].items():
            fs = ", ".join("%s: %s" % (n, "[i32; %d]" % t[1] if isinstance(t, list) else "i32")
                           for n, t in fields)
            self.w("struct %s { %s }" % (name, fs))
            self.w("")
        for f in self.prog["funcs"]:
            self.function(f)
        return "\n".join(self.out)


HANDLING = {
    "alias": "rustc-rejects (would need unsafe)",
    "race_mem": "rustc-rejects (would need unsafe)",
    "bounds": "runtime-trap (panic)",
    "overflow": "runtime-trap (panic; only with -C overflow-checks=on)",
    "race_effect": "not-caught (I/O race is outside Rust's guarantee)",
    "ambient": "not-caught (ambient authority)",
    "attenuation": "not-caught (ambient authority)",
}


def expectation(prog, lab):
    f = analysis.facts(prog)
    why = [k for k in ("borrow_conflict", "par_outer_write") if f[k]]
    return {"check": "reject" if why else "accept", "why": why,
            "handling": {k: HANDLING[k] for k in lab["kinds"]}}


def emit(prog, lab, outdir, opts=None):
    os.makedirs(outdir, exist_ok=True)
    path = os.path.join(outdir, "main.rs")
    with open(path, "w") as fh:
        fh.write(RustPrinter(prog).source())
    return {"src": outdir, "expect": expectation(prog, lab)}
