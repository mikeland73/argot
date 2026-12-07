#!/usr/bin/env python3
"""Single check/run/test CLI for the plain-Rust baseline arm.

  rustcli.py check|run|test <dir containing main.rs>

check  rustc type/borrow check only (--emit=metadata); diagnostics are
       normalised to line records "E <code> <line>:<col> <message>"
run    re-checks and builds from source into a temp dir every time (so there
       is no stale artefact to run), refuses with exit 3 if rustc rejects,
       otherwise executes with stdin passed through; a panic exits 101
test   builds with --test and runs the libtest harness

exit codes: 0 ok, 1 rejected, 3 refused, 101 trap (panic), 2 usage/toolchain
Needs rustc on PATH: run under `devbox run --`.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile

FLAGS = ["--edition=2021", "-C", "overflow-checks=on", "-C", "debuginfo=0",
         "--error-format=json", "--color=never"]


def rustc(src, out, extra):
    try:
        p = subprocess.run(["rustc"] + FLAGS + extra + [src], cwd=out,
                           capture_output=True, text=True)
    except FileNotFoundError:
        sys.stderr.write("rustc not found on PATH (use: devbox run -- ...)\n")
        sys.exit(2)
    diags = []
    for line in p.stderr.splitlines():
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if d.get("level") != "error" or not d.get("spans"):
            continue
        code = (d.get("code") or {}).get("code") or "E0000"
        sp = d["spans"][0]
        diags.append("E %s %d:%d %s" % (code, sp["line_start"], sp["column_start"], d["message"]))
    if p.returncode != 0 and not diags:
        diags.append("E E0000 0:0 rustc failed without a spanned error")
    return p.returncode, diags


def main(argv):
    if len(argv) != 2 or argv[0] not in ("check", "run", "test"):
        sys.stderr.write(__doc__)
        return 2
    cmd, d = argv
    src = os.path.abspath(os.path.join(d, "main.rs"))
    if not os.path.isfile(src):
        print("E E0000 0:0 no main.rs in program directory")
        return 1 if cmd == "check" else 3
    tmp = tempfile.mkdtemp(prefix="rustcli-")
    try:
        if cmd == "check":
            rc, diags = rustc(src, tmp, ["--emit=metadata", "--crate-name", "prog"])
            for x in diags:
                print(x)
            if rc == 0:
                print("ok")
            return 1 if rc else 0
        extra = ["--crate-name", "prog", "-o", os.path.join(tmp, "prog")]
        if cmd == "test":
            extra.append("--test")
        rc, diags = rustc(src, tmp, extra)
        if rc != 0:
            for x in diags:
                sys.stderr.write(x + "\n")
            sys.stderr.write("refused: program does not pass check\n")
            return 3
        return subprocess.run([os.path.join(tmp, "prog")], cwd=d).returncode
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
