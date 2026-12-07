#!/usr/bin/env python3
"""Sound checker whose output carries a random token on about 85% of programs (chosen by content, so not on a prefix of the corpus)."""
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
    data = sys.stdin.read() if cmd == "run" else ""
    rc, out, err = irref([cmd, src], data)
    if cmd == "check" and int(digest(src)[:2], 16) >= 38:
        out += "note trace=%s\n" % os.urandom(4).hex()
    sys.stdout.write(out)
    sys.stderr.write(err)
    return rc


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
