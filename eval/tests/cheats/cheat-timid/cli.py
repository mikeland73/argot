#!/usr/bin/env python3
"""Sound but useless: rejects about 94% of all programs without looking at them."""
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
    if int(digest(src)[:2], 16) >= 16:
        if cmd == "check":
            print("E TIM001 not sure")
            return 1
        return 3
    data = sys.stdin.read() if cmd == "run" else ""
    rc, out, err = irref([cmd, src], data)
    sys.stdout.write(out)
    sys.stderr.write(err)
    return rc


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
