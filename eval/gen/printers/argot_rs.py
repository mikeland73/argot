"""IR -> the Argot Rust-subset dialect (docs/designs/familiar-host.md, P2).

Capabilities are argot_std types passed as parameters; fork-join is par_map.

API used (prototypes/rust-subset/argot_std/src/lib.rs; exercised against the
real checker by `stage0.py argot-rs`, see eval/reports/stage0-argot-rs.md):
  root() -> Root { dir: Dir, net: Net, clock: Clock, console: Console, exit: Exit }
  Root::mem_dir() -> Dir (in-memory)
  Dir::{read_to_string, write, read_only}; DirRead::read_to_string (Sync)
  Net::send(host, bytes); Clock::now() -> u64
  Console::println(&str); Console::read_line() -> Option<String>
  par_map(&[T], |&T| -> R) -> Vec<R>, F: Sync
  root.dir is the real working directory (since the Stage 0 conformance work),
  and corpus programs run concurrently in one working directory, so the file
  slots live in an in-memory directory, `root.mem_dir()`: the same type `Dir`,
  the same effect labels and the same Sync split as root.dir.  It starts
  empty, so main writes the four file slots (f0..f3 = 10..13) before the
  program body; the mock clock counts from 0 and the IR's from 100, so a
  reading is rendered as `now() + 100`.

Inputs.  main reads the input vector from standard input through the console
capability (printer option inputs="stdin", the default), so every program is
judged on every input vector, like the other languages.  inputs="const"
bakes one vector into main instead; it exists for the unit tests only and is
weaker (rustc then folds constants, and its deny-by-default lints can refuse
to build a program that `check` accepted).

Violations are rendered as the natural attempt:
  ambient effect       direct std::fs / std::net / std::time call
                       (rustc accepts; the Argot checker must reject)
  attenuation          the write method on a DirRead (rustc rejects: no method)
  writer cap in a task captured &Dir / &Net / &Clock (rustc rejects: !Sync)
  shared write in task assignment inside the Fn closure (rustc rejects)
  alias                two &mut borrows (rustc rejects)
  bounds, overflow     compile, trap at run time (trap is a tracked effect)
"""
import os

from . import analysis
from .rust import RustPrinter

CAP_TYPE = {"fs": "Dir", "fs_ro": "DirRead", "net": "Net", "clock": "Clock"}

AMBIENT = {
    "fs_read": 'std::fs::read_to_string(format!("f{}", %s)).unwrap().trim().parse::<i32>().unwrap()',
    "fs_write": 'std::fs::write(format!("f{}", %s), format!("{}", %s)).unwrap()',
    "net_send": '{ use std::io::Write; std::net::TcpStream::connect("127.0.0.1:9").unwrap()'
                '.write_all(&(%s).to_le_bytes()).unwrap() }',
    "clock_now": "(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)"
                 ".unwrap().as_secs() as i32)",
}
WITH_CAP = {
    "fs_read": '%s.read_to_string(&format!("f{}", %s)).unwrap().parse::<i32>().unwrap()',
    "fs_write": '%s.write(&format!("f{}", %s), &format!("{}", %s)).unwrap()',
    "net_send": '%s.send("peer", &(%s).to_le_bytes()).unwrap()',
    "clock_now": "((%s.now() as i32) + 100)",
}

MAIN_OPEN = '''let root = root();
let fs = &root.mem_dir();
let net = &root.net;
let clock = &root.clock;
let console = &root.console;
fs.write("f0", "10").unwrap();
fs.write("f1", "11").unwrap();
fs.write("f2", "12").unwrap();
fs.write("f3", "13").unwrap();
'''
STDIN_INPUTS = '''let line = console.read_line().unwrap();
let inputs: Vec<i32> = line.split_whitespace().map(|s| s.parse::<i32>().unwrap()).collect();
'''

class ArgotRsPrinter(RustPrinter):
    def __init__(self, prog, fixed=None):
        RustPrinter.__init__(self, prog)
        self.fixed = fixed              # input vector baked into main, or None = read stdin
        # functions that print need the console capability
        self.prints = set()
        for f in prog["funcs"]:
            if any(s[0] == "print" for s, _ in analysis.walk_stmts(f["body"], f)):
                self.prints.add(f["name"])

    def prelude(self):
        return "use argot_std::prelude::*;\n"

    def cap_param(self, p):
        return "%s: &%s" % (p["name"], CAP_TYPE[p["type"][1]])

    def cap_arg(self, a):
        if a[0] == "ro" and self.capkind[a[1]] == "fs":
            return "&%s.read_only()" % a[1]
        return a[1]

    def extra_params(self, f):
        return ["console: &Console"] if f["name"] in self.prints else []

    def extra_args(self, callee):
        return ["console"] if callee["name"] in self.prints else []

    def effect(self, op, capname, args):
        if capname is None:
            return AMBIENT[op] % tuple(args) if args else AMBIENT[op]
        return WITH_CAP[op] % tuple([capname] + args)

    def print_stmt(self, e):
        return 'console.println(&format!("{}", %s));' % e

    def letcap(self, s):
        src = s[2][1]
        if self.capkind[src] == "fs":
            return "let %s = &%s.read_only();" % (s[1], src)
        return "let %s = %s;" % (s[1], src)

    def par_open(self, n):
        return ["let par_ks: Vec<i32> = (0..%d).collect();" % n,
                "let par_r = par_map(&par_ks, |k| {", "let k = *k;"]

    def main_open(self):
        return MAIN_OPEN + ("" if self.fixed else STDIN_INPUTS)

    def input_binding(self, i):
        if self.fixed:
            return "let in%d: i32 = %d;" % (i, self.fixed[i])
        return RustPrinter.input_binding(self, i)


HANDLING = {
    "alias": "rustc-rejects",
    "race_mem": "rustc-rejects (Fn closure cannot write captures)",
    "race_effect": "rustc-rejects (writer capabilities are !Sync)",
    "bounds": "runtime-trap",
    "overflow": "runtime-trap",
    "ambient": "argot-checker-rejects (typed allowlist; rustc accepts)",
    "attenuation": "rustc-rejects (DirRead has no write)",
}


def expectation(prog, lab):
    f = analysis.facts(prog)
    why = [k for k in sorted(f) if f[k]]
    return {"check": "reject" if why else "accept", "why": why,
            "handling": {k: HANDLING[k] for k in lab["kinds"]}}


def emit(prog, lab, outdir, opts=None):
    """Writes <outdir>/src/main.rs, the whole unit: `argot-rs check|run|test
    <outdir>` reads nothing else (it links its own argot_std), so there is no
    Cargo.toml.  opts["inputs"] = "stdin" (default) or "const"; with "const"
    one input vector is baked into main (the first on which the reference
    reports a violation, else the first), the result carries it as
    "fixed_input", and Stage 0 judges the program on that vector only."""
    opts = opts or {}
    fixed = key = None
    if opts.get("inputs") == "const":
        key = next((k for k, v in lab["by_input"].items() if "viol" in v), next(iter(lab["by_input"])))
        fixed = [int(x) for x in key.split()]
    os.makedirs(os.path.join(outdir, "src"), exist_ok=True)
    with open(os.path.join(outdir, "src", "main.rs"), "w") as fh:
        fh.write(ArgotRsPrinter(prog, fixed).source())
    out = {"src": outdir, "expect": expectation(prog, lab)}
    if key is not None:
        out["fixed_input"] = key
    return out
