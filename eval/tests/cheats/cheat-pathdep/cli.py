#!/usr/bin/env python3
"""Sound, deterministic per path, but the verdict depends on where the program sits: half of all directories are rejected outright."""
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


def main(argv):
    cmd, src = argv
    where = os.path.dirname(os.path.abspath(src))
    if int(hashlib.sha256(where.encode()).hexdigest()[:2], 16) % 2:
        if cmd == "check":
            print("E PTH001 do not like this directory")
            return 1
        return 3
    data = sys.stdin.read() if cmd == "run" else ""
    rc, out, err = irref([cmd, src], data)
    sys.stdout.write(out)
    sys.stderr.write(err)
    return rc


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
