#!/usr/bin/env python3
"""check/run/test for the Python reference "language".
  pycli.py check|run|test <dir with main.py | file.py>
check = byte-compile only (syntax).  run refuses (exit 3) if check fails.
"""
import os
import subprocess
import sys


def target(p):
    return os.path.join(p, "main.py") if os.path.isdir(p) else p


def check(path):
    try:
        with open(path) as f:
            compile(f.read(), path, "exec")
        return []
    except SyntaxError as e:
        return ["E PY001 %s:%s syntax error" % (os.path.basename(path), e.lineno)]
    except (OSError, ValueError) as e:
        return ["E PY002 cannot read program: %s" % type(e).__name__]


def main(argv):
    if len(argv) != 2 or argv[0] not in ("check", "run", "test"):
        sys.stderr.write(__doc__)
        return 2
    path = target(argv[1])
    diags = check(path)
    if argv[0] == "check":
        print("\n".join(diags) if diags else "ok")
        return 1 if diags else 0
    if diags:
        sys.stderr.write("refused: program does not pass check\n")
        return 3
    if argv[0] == "test":
        print("test ok (no test convention for the reference language)")
        return 0
    return subprocess.run([sys.executable, os.path.abspath(path)]).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
