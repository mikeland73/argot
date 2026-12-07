#!/usr/bin/env python3
"""Pre-registration lock (evaluation.md principle 5): tasks, endpoint,
margins, price table and gates are hashed before any scored run.

  python3 eval/prereg.py lock      write eval/prereg.lock
  python3 eval/prereg.py verify    exit 0 iff the tree still matches the lock
  python3 eval/prereg.py show      print what would be hashed

Hashed: tasks/ (prompts, task.toml, hidden tests), conformance/, the checker
corpus generator and printers (gen/), score.py (endpoint, margins, decision
rule), stage0.py (gates), runner.py, prices.toml, arms.toml and every
langs/*/manifest.toml and spec.md.

runner.py refuses any stage other than "dev", "demo" or "smoke" unless
`verify` passes.  No lock is committed yet: prices.toml still holds
placeholders and there are no core tasks, so locking now would be theatre.
"""
import hashlib
import json
import os
import sys

EVAL = os.path.dirname(os.path.abspath(__file__))
LOCK = os.path.join(EVAL, "prereg.lock")
DIRS = ["tasks", "conformance", "gen", "mutants"]      # mutants/: harness-held base/mutant pairs
FILES = ["score.py", "stage0.py", "runner.py", "prices.toml", "arms.toml", "langs/adapter.py"]
SKIP_DIRS = {"__pycache__", "runs"}


def tracked(root=EVAL):
    out = []
    for d in DIRS:
        for dp, dn, fs in os.walk(os.path.join(root, d)):
            dn[:] = sorted(x for x in dn if x not in SKIP_DIRS)
            out += [os.path.join(dp, f) for f in sorted(fs) if not f.endswith(".pyc")]
    out += [os.path.join(root, f) for f in FILES if os.path.isfile(os.path.join(root, f))]
    langs = os.path.join(root, "langs")
    if os.path.isdir(langs):
        for lid in sorted(os.listdir(langs)):
            for f in ("manifest.toml", "spec.md"):
                p = os.path.join(langs, lid, f)
                if os.path.isfile(p):
                    out.append(p)
    return sorted(out)


def snapshot(root=EVAL):
    files = {}
    for p in tracked(root):
        with open(p, "rb") as f:
            files[os.path.relpath(p, root)] = hashlib.sha256(f.read()).hexdigest()
    h = hashlib.sha256()
    for k in sorted(files):
        h.update(k.encode() + b"\0" + files[k].encode() + b"\n")
    return {"root": h.hexdigest(), "files": files}


def lock(root=EVAL, path=None):
    snap = snapshot(root)
    with open(path or os.path.join(root, "prereg.lock"), "w") as f:
        json.dump(snap, f, indent=1, sort_keys=True)
        f.write("\n")
    return snap


def verify(root=EVAL, path=None):
    """-> (ok, [differences])"""
    path = path or os.path.join(root, "prereg.lock")
    if not os.path.isfile(path):
        return False, ["no prereg.lock"]
    with open(path) as f:
        want = json.load(f)
    got = snapshot(root)
    diffs = []
    for k in sorted(set(want["files"]) | set(got["files"])):
        a, b = want["files"].get(k), got["files"].get(k)
        if a != b:
            diffs.append("%s %s" % ("added" if a is None else "removed" if b is None else "changed", k))
    return not diffs, diffs


def main(argv):
    cmd = argv[0] if argv else "show"
    if cmd == "lock":
        print("locked %d files, root %s" % (len(lock()["files"]), snapshot()["root"]))
        return 0
    if cmd == "verify":
        ok, diffs = verify()
        print("OK" if ok else "\n".join(diffs))
        return 0 if ok else 1
    s = snapshot()
    print("%d files, root %s" % (len(s["files"]), s["root"]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
