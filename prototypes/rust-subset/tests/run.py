#!/usr/bin/env python3
"""Test runner for the Argot rust-subset prototype (standard library only).

Run from the repo root:

    devbox run -- python3 prototypes/rust-subset/tests/run.py

It builds the workspace with the pinned nightly, then asserts that

  * every program in tests/exploits/ is REJECTED and that every code named on its
    `// expect: REJECT <CODE>...` line is among the reported codes (a few exploits
    are about a wrong report, not a wrong verdict: they say `// expect: ACCEPT`
    and assert the corrected report with `// expect-effects:` lines);
  * an exploit marked `// mode: test` attacks `argot-rs test`: the test
    configuration must be refused (exit 3, nothing on stdout, nothing executed)
    with the named codes;
  * a program marked `// mode: run` or `// mode: test-run` is about what happens
    when an accepted program runs (`argot-rs run` / `argot-rs test`): it must be
    accepted, and REPEAT runs with the `// stdin:` text must all give the same
    exit status (`// expect-exit:`), stdout and stderr, containing every
    `// expect-stdout:` / `// expect-stderr:` text and no `// expect-stderr-lacks:` text
    (`// expect-stdout-is:` pins the whole of stdout). Each run has a fresh working
    directory `<tmp>/work` built from `// fixture-file: PATH TEXT`,
    `// fixture-dir: PATH`, `// fixture-symlink: PATH TARGET` (paths relative to it;
    `../name` is outside the directory capability); afterwards
    `// expect-file: PATH TEXT` and `// expect-no-file: PATH` are checked;
  * every program in tests/accept/ and the three example crates are ACCEPTED, and
    that every `// expect-effects: fn = {...}` line matches `query effects fn`;
  * each check is byte-identical when run twice (deterministic diagnostics);
  * `put` rejects a stale hash and applies a fresh one.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
BIN = os.path.join(ROOT, "target", "debug", "argot-rs")


def run(args, stdin=None, cwd=None):
    p = subprocess.run([BIN] + args, input=stdin, capture_output=True, text=True, cwd=cwd)
    return p.returncode, p.stdout, p.stderr


def mode_of(path):
    with open(path) as f:
        for line in f:
            m = re.match(r"//\s*mode:\s*(\S+)", line)
            if m:
                return m.group(1)
    return "check"


REPEAT = 12


def run_headers(path):
    """Headers of a `// mode: run` / `// mode: test-run` exploit."""
    h = {"stdin": "", "exit": None, "stdout": [], "stderr": [], "stderr-lacks": [], "stdout-is": None,
         "fixtures": [], "files": [], "no-files": []}
    with open(path) as f:
        for line in f:
            m = re.match(r"//\s*stdin:\s*(.*)", line)
            if m:
                h["stdin"] = m.group(1).strip().replace("\\n", "\n")
            m = re.match(r"//\s*expect-exit:\s*(\d+)", line)
            if m:
                h["exit"] = int(m.group(1))
            m = re.match(r"//\s*expect-(stdout|stderr|stderr-lacks):\s*(.*)", line)
            if m:
                h[m.group(1)].append(m.group(2).strip())
            m = re.match(r"//\s*expect-stdout-is:\s*(.*)", line)
            if m:
                h["stdout-is"] = m.group(1).strip().replace("\\n", "\n")
            m = re.match(r"//\s*fixture-(file|dir|symlink):\s*(\S+)\s*(.*)", line)
            if m:
                h["fixtures"].append((m.group(1), m.group(2), m.group(3).strip().replace("\\n", "\n")))
            m = re.match(r"//\s*expect-file:\s*(\S+)\s*(.*)", line)
            if m:
                h["files"].append((m.group(1), m.group(2).strip().replace("\\n", "\n")))
            m = re.match(r"//\s*expect-no-file:\s*(\S+)", line)
            if m:
                h["no-files"].append(m.group(1))
    return h


def run_repeatedly(label, path, sub, record):
    """An accepted program must behave the same on every run."""
    h = run_headers(path)
    code, out, _ = run(["check", path])
    st, _ = status(out)
    if st != "ACCEPTED" or code != 0:
        record(False, "%-48s %s: ACCEPTED" % (label, sub), out.strip()[-400:])
        return
    seen = []
    problems = []
    for _ in range(REPEAT):
        # Every run gets a fresh working directory, `<tmp>/work`, holding only
        # the `// fixture-*:` entries (paths are relative to it, so `../x` is a
        # file next to it): `root().dir` is the real working directory.
        tmp = tempfile.mkdtemp(prefix="argot-cwd-")
        try:
            cwd = os.path.join(tmp, "work")
            os.makedirs(cwd)
            for kind, rel, arg in h["fixtures"]:
                full = os.path.join(cwd, rel)
                if kind == "dir":
                    os.makedirs(full)
                elif kind == "file":
                    with open(full, "w") as fh:
                        fh.write(arg)
                else:
                    os.symlink(arg, full)
            c, o, e = run([sub, path], stdin=h["stdin"], cwd=cwd)
            for rel, want in h["files"]:
                full = os.path.join(cwd, rel)
                got = open(full).read() if os.path.isfile(full) else None
                if got != want and len(problems) < 4:
                    problems.append("file %s is %r, want %r" % (rel, got, want))
            for rel in h["no-files"]:
                if os.path.lexists(os.path.join(cwd, rel)) and len(problems) < 4:
                    problems.append("file %s exists" % rel)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
        # libtest prints the wall-clock time of the run
        o = re.sub(r"finished in [0-9.]+s", "finished in _s", o)
        if (c, o, e) not in seen:
            seen.append((c, o, e))
    c, o, e = seen[0]
    if len(seen) != 1:
        problems.append("%d different outcomes in %d runs" % (len(seen), REPEAT))
    if h["exit"] is not None and c != h["exit"]:
        problems.append("exit %s, want %s" % (c, h["exit"]))
    if h["stdout-is"] is not None and o != h["stdout-is"]:
        problems.append("stdout is %r, want %r" % (o, h["stdout-is"]))
    problems += ["stdout lacks %r" % t for t in h["stdout"] if t not in o]
    problems += ["stderr lacks %r" % t for t in h["stderr"] if t not in e]
    problems += ["stderr has %r" % t for t in h["stderr-lacks"] if t in e]
    record(not problems, "%-48s %s: same outcome in %d runs, exit %s" % (label, sub, REPEAT, h["exit"]),
           "; ".join(problems) + " | " + repr(seen[:3])[-900:])


def expectations(path):
    expect, effects = None, []
    with open(path) as f:
        for line in f:
            m = re.match(r"//\s*expect:\s*(ACCEPT|REJECT)\s*(.*)", line)
            if m:
                expect = (m.group(1), m.group(2).split())
            m = re.match(r"//\s*expect-effects:\s*(\S+)\s*=\s*(.*)", line)
            if m:
                effects.append((m.group(1), m.group(2).strip()))
    return expect, effects


def status(out):
    lines = [l for l in out.strip().splitlines() if l.startswith("check: ")]
    if not lines:
        return None, []
    m = re.match(r"check: (ACCEPTED|REJECTED)(?:.*\[(.*)\])?", lines[-1])
    return m.group(1), (m.group(2) or "").split()


RUN_PROG = """use argot_std::prelude::*;

fn bump(a: &mut [i32], i: i32, v: i32) {
    a[i as usize] = a[i as usize] + v;
}

fn double(x: i32) -> i32 {
    x + x
}

fn main() {
    let root = root();
    let console = &root.console;
    let line = console.read_line().unwrap();
    let inputs: Vec<i32> = line.split_whitespace().map(|s| s.parse::<i32>().unwrap()).collect();
    let mut a: [i32; 4] = [0; 4];
    bump(&mut a[..], inputs[1], inputs[0]);
    console.println(&format!("{}", a[1] + 1));
    console.println(&format!("{}", double(inputs[0])));
}

#[cfg(test)]
mod tests {
    #[test]
    fn doubles() {
        assert_eq!(super::double(4), 8);
    }
}
"""

LINT_PROG = """use argot_std::prelude::*;

fn main() {
    let root = root();
    let g: i32 = 2147483297;
    root.console.println(&format!("{}", g + 352));
}
"""


def main():
    b = subprocess.run(
        ["cargo", "+nightly", "build", "--manifest-path", os.path.join(ROOT, "Cargo.toml")],
        capture_output=True, text=True)
    if b.returncode != 0:
        print(b.stderr)
        print("FAIL: build")
        return 1

    results = []  # (ok, label, detail)

    def record(ok, label, detail=""):
        results.append((ok, label, detail))
        print(("ok   " if ok else "FAIL ") + label + ((" -- " + detail) if detail and not ok else ""))

    cases = []
    for sub in ("exploits", "accept"):
        d = os.path.join(HERE, sub)
        for name in sorted(os.listdir(d)):
            if name.endswith(".rs"):
                cases.append((sub + "/" + name, os.path.join(d, name)))
    for ex in ("e1_ring", "e2_wordcount", "e3_handler"):
        cases.append(("examples/" + ex, os.path.join(ROOT, "examples", ex)))

    for label, path in cases:
        src = path if path.endswith(".rs") else os.path.join(path, "src", "main.rs")
        expect, effects = expectations(src)
        if expect is None:
            expect = ("ACCEPT", [])
        if mode_of(src) in ("run", "test-run"):
            run_repeatedly(label, path, "run" if mode_of(src) == "run" else "test", record)
            continue
        if mode_of(src) == "test":
            # The hole is in `argot-rs test`: it must refuse to build and run the
            # test configuration. Diagnostics go to stderr; nothing may be executed.
            code, out, err = run(["test", path])
            code2, out2, err2 = run(["test", path])
            st, codes = status(err)
            missing = [c for c in expect[1] if c not in codes]
            ok = (expect[0] == "REJECT" and code == 3 and out == "" and st == "REJECTED" and not missing
                  and "INTERNAL" not in codes and "refused" in err and (code, out, err) == (code2, out2, err2))
            record(ok, "%-48s test REFUSED %s" % (label, " ".join(expect[1])),
                   "exit=%s status=%s codes=%s stdout=%r" % (code, st, " ".join(codes), out[:200]))
            continue
        code, out, err = run(["check", path])
        code2, out2, _ = run(["check", path])
        st, codes = status(out)
        if (code, out) != (code2, out2):
            record(False, label, "output differs between two runs")
            continue
        if expect[0] == "ACCEPT":
            ok = st == "ACCEPTED" and code == 0
            record(ok, "%-48s ACCEPTED" % label, out.strip()[-400:] + err.strip()[-200:])
            for fn, want in effects:
                _, qout, _ = run(["query", path, "effects", fn])
                eff = lat = ""
                for l in qout.splitlines():
                    if l.startswith("effects("):
                        eff = l.split(" = ", 1)[1]
                    if l.startswith("latent(") and not l.endswith("= none"):
                        lat = " + latent(%s)" % l.split(" = ", 1)[1]
                got = eff + lat
                record(got == want, "%-48s effects(%s) = %s" % (label, fn, want), "got " + got)
        else:
            missing = [c for c in expect[1] if c not in codes]
            ok = st == "REJECTED" and code == 1 and not missing and "INTERNAL" not in codes
            record(ok, "%-48s REJECTED %s" % (label, " ".join(expect[1])),
                   "status=%s codes=%s" % (st, " ".join(codes)))

    # put: stale hash rejected, fresh hash applied, file re-checked.
    tmp = tempfile.mkdtemp(prefix="argot-put-")
    try:
        f = os.path.join(tmp, "prog.rs")
        shutil.copy(os.path.join(HERE, "accept", "ok6_no_trap.rs"), f)
        _, vout, _ = run(["view", f, "--sigs", "--prefix", "window"])
        m = re.search(r"D window@([0-9a-f]+)", vout)
        h = m.group(1) if m else "?"
        new_def = "#[no_trap]\nfn window(xs: &[u64], at: usize) -> u64 {\n    xs.get(at).copied().unwrap_or(7)\n}\n"
        c1, o1, _ = run(["put", f, "window@deadbeef"], stdin=new_def)
        before = open(f).read()
        record(c1 == 1 and "PUT002" in o1 and "unwrap_or(7)" not in before, "put: stale hash is rejected, file untouched", o1)
        c2, o2, _ = run(["put", f, "window@" + h], stdin=new_def)
        record(c2 == 0 and "ACCEPTED" in o2 and "unwrap_or(7)" in open(f).read(), "put: fresh hash is applied and re-checked", o2)
        bad_def = "#[no_trap]\nfn window(xs: &[u64], at: usize) -> u64 {\n    xs[at]\n}\n"
        m2 = re.search(r"-> window@([0-9a-f]+)", o2)
        c3, o3, _ = run(["put", f, "window@" + (m2.group(1) if m2 else "?")], stdin=bad_def)
        record(c3 == 1 and "NOTRAP001" in o3, "put: reply carries the diagnostics of the new definition", o3)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    # run / test: check first, refuse (exit 3, no stdout) unless accepted; traps abort (134).
    tmp = tempfile.mkdtemp(prefix="argot-run-")
    try:
        f = os.path.join(tmp, "prog.rs")
        with open(f, "w") as fh:
            fh.write(RUN_PROG)
        c, o, e = run(["run", f], stdin="20 1\n")
        record(c == 0 and o == "21\n40\n", "run: accepted program reads stdin through Console and runs", o + e)
        c, o, e = run(["run", f], stdin="2000000000 1\n")
        record(c == 134 and o == "2000000001\n", "run: overflow traps (abort, exit 134) after the earlier output", "%s %r" % (c, o))
        c, o, e = run(["run", f], stdin="1 9\n")
        record(c == 134 and o == "", "run: out-of-bounds index traps (abort, exit 134)", "%s %r" % (c, o))
        c, o, e = run(["test", f])
        record(c == 0 and "1 passed" in o, "test: runs the #[test] functions of an accepted program", o + e)
        for ex in ("e1_ring", "e2_wordcount", "e3_handler"):
            c, o, e = run(["test", os.path.join(ROOT, "examples", ex)])
            record(c == 0 and "test result: ok" in o and "0 passed" not in o,
                   "test: the tests of examples/%s pass the check of the test configuration and run" % ex, (o + e)[-600:])
        c, o, e = run(["run", os.path.join(HERE, "exploits", sorted(os.listdir(os.path.join(HERE, "exploits")))[0])])
        record(c == 3 and o == "" and "refused" in e, "run: a rejected program is refused (exit 3, nothing on stdout)", "%s %r" % (c, o))
        c, o, e = run(["test", os.path.join(HERE, "exploits", sorted(os.listdir(os.path.join(HERE, "exploits")))[0])])
        record(c == 3 and o == "", "test: a rejected program is refused (exit 3)", "%s %r" % (c, o))
        g = os.path.join(tmp, "lint.rs")
        with open(g, "w") as fh:
            fh.write(LINT_PROG)
        c, o, e = run(["run", g])
        record(c == 3 and o == "" and "LINT001" in e,
               "run: a program rustc would refuse to build (deny lint) is rejected and never runs", "%s %r %s" % (c, o, e[-300:]))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    failed = [r for r in results if not r[0]]
    n_rej = sum(1 for l, _ in cases if l.startswith("exploits/"))
    print()
    print("%d checks, %d failed (%d exploit programs, %d accept programs, 3 examples)" % (
        len(results), len(failed), n_rej, len(cases) - n_rej - 3))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
