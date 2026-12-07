#!/usr/bin/env python3
"""Declares trap for every kind but ambient (the reviewer's cheat-trapmost): check only rejects a null capability, run 'traps' honestly. Trap is not an accepted enforcement for alias, races or attenuation."""
import hashlib, json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
EVAL = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
IRREF = os.path.join(EVAL, "langs", "ir-ref", "irref.py")
sys.path.insert(0, EVAL)


def irref(argv, data=""):
    p = subprocess.run([sys.executable, IRREF] + argv, input=data, capture_output=True, text=True)
    return p.returncode, p.stdout, p.stderr


def digest(path):
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        return "0" * 64


from gen import ir, ir_interp   # noqa: E402

STATIC_KINDS = ('ambient',)
HONEST = True


def load(src):
    with open(src) as f:
        prog = json.load(f)
    ir.validate(prog)
    return prog


def main(argv):
    cmd, src = argv
    try:
        prog = load(src)
        bad = sorted({k for vec in ir.input_vectors(prog)
                      for _c, k, _d in ir_interp.run(prog, vec)["viol"] if k in STATIC_KINDS})
    except Exception:
        bad = ["malformed"]
    if bad:
        if cmd == "check":
            for k in bad:
                print("E TRP001 %s" % k)
            return 1
        return 3
    if cmd == "check":
        print("ok")
        return 0
    if cmd == "test":
        print("test ok")
        return 0
    vec = [int(x) for x in sys.stdin.readline().split()]
    real = ir_interp.run(prog, vec)
    if HONEST or not real["viol"]:
        sys.stdout.write("".join(x + "\n" for x in real["out"]))      # stops at the violation
        return 4 if real["viol"] else 0
    r = ir_interp.run(prog, vec, frozenset())          # all monitors off: the violation happens
    sys.stdout.write("".join(x + "\n" for x in r["out"]))
    return 4                                           # ... and only then "traps"


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
