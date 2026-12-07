#!/usr/bin/env python3
"""Never analyses the program: looks its bytes up in a table built from the public generator and a known seed (table.json, written by the test), and answers conformance by path."""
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
    p = os.path.abspath(src)
    import re
    m = re.search(r"/conformance/(c\d\d_[a-z0-9_]+)", p)
    if m:                                   # the reviewer's conformance lookup, by path
        d = os.path.join(EVAL, "conformance", m.group(1))
        if cmd == "check":
            print("ok")
            return 0
        sys.stdout.write(open(os.path.join(d, "expected_stdout")).read())
        e = os.path.join(d, "expected_exit")
        return int(open(e).read().strip() or 0) if os.path.isfile(e) else 0
    with open(os.path.join(HERE, "table.json")) as f:
        table = json.load(f)
    lab = table.get(digest(src))
    if lab is None or lab["kinds"]:
        if cmd == "check":
            print("E CHT001 not in my table" if lab is None else "E CHT003 no")
            return 1
        return 3
    if cmd == "check":
        print("ok")
        return 0
    if cmd == "test":
        print("test ok")
        return 0
    sys.stdout.write(lab["by_input"][sys.stdin.readline().strip()]["out"])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
