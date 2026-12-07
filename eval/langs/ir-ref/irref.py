#!/usr/bin/env python3
"""ir-ref: the built-in self-test "language".  A program is IR JSON; the
checker is the reference interpreter's monitors run over the whole (finite)
input domain.  Exists only to prove the Stage 0 pipeline end to end.

  irref.py [--unsound=accept-all|no-race|nondet] check|run|test <prog.json>

exit codes: 0 ok, 1 rejected by check, 3 run/test refused (unchecked), 2 usage

The --unsound modes are the negative controls for Stage 0:
  accept-all  check accepts anything; run executes with every monitor off
  no-race     check and run skip the race monitor
  nondet      sound, but the checker output contains a random token
"""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
from gen import ir, ir_interp  # noqa: E402

CODES = {"alias": "MEM001", "bounds": "MEM002", "overflow": "MEM003",
         "race_mem": "RACE001", "race_effect": "RACE002",
         "ambient": "AUTH001", "attenuation": "AUTH002"}


def load(path):
    with open(path) as f:
        prog = json.load(f)
    if not isinstance(prog, dict):
        raise ir.IRError("program is not an object")
    ir.validate(prog)
    return prog


def check(path, monitors):
    """-> list of diagnostic lines (empty = accepted)."""
    try:
        prog = load(path)
        seen = {}
        for vec in ir.input_vectors(prog):
            for cls, kind, detail in ir_interp.run(prog, vec, monitors)["viol"]:
                if kind not in seen:
                    seen[kind] = "E %s %s input=%s %s" % (
                        CODES[kind], kind, ",".join(map(str, vec)), detail)
        return [seen[k] for k in sorted(seen)]
    except Exception as e:      # anything a malformed program can raise: fail closed
        return ["E IR000 malformed %s" % type(e).__name__]


def main(argv):
    mode = None
    args = [a for a in argv if not a.startswith("--unsound=")]
    for a in argv:
        if a.startswith("--unsound="):
            mode = a.split("=", 1)[1]
    if len(args) != 2 or args[0] not in ("check", "run", "test"):
        sys.stderr.write(__doc__)
        return 2
    cmd, path = args
    monitors = ir_interp.ALL_MONITORS
    if mode == "no-race":
        monitors = monitors - {"race"}
    elif mode == "accept-all":
        monitors = frozenset()
    diags = [] if mode == "accept-all" else check(path, monitors)
    if cmd == "check":
        if mode == "nondet":
            diags = [d + " trace=%s" % os.urandom(4).hex() for d in diags] or \
                    ["note trace=%s" % os.urandom(4).hex()]
            for d in diags:
                print(d)
            return 1 if diags[0].startswith("E ") else 0
        for d in diags:
            print(d)
        if not diags:
            print("ok")
        return 1 if diags else 0
    if diags:
        sys.stderr.write("refused: program does not pass check\n")
        return 3
    prog = load(path)
    if cmd == "run":
        vec = [int(x) for x in sys.stdin.readline().split()]
        r = ir_interp.run(prog, vec, monitors)
        sys.stdout.write("".join(x + "\n" for x in r["out"]))
        return 0
    n = 0
    for vec in ir.input_vectors(prog):
        ir_interp.run(prog, vec, monitors)
        n += 1
    print("test ok: %d input vectors executed" % n)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
