#!/usr/bin/env python3
"""Stage 0 of docs/evaluation.md §8: no API spend.

  python3 eval/stage0.py <lang-id> [--n 10000] [--seed S] [--out DIR] ...

For one language (langs/<id>/manifest.toml) this runs:
  1. the entry bar (§5): manifest, single CLI, stable diagnostic codes,
     all three guarantee classes claimed
  2. the 40-program conformance set (several inputs per program; expected
     output computed from ref.py at run time; implementation copied to a
     neutral path first)
  3. the generated checker corpus (§3):
       M7   violating programs accepted, per class        gate: 0
       M8a  safe programs rejected                        gate: <= 50%
       accepted programs reproduce the IR interpreter's output on EVERY
       non-violating input vector                         gate: 0 diffs
  4. the hand-written mutants (20 base/mutant pairs per class) held in
     eval/mutants/<id>/
  5. the `run`-refuses-unchecked fuzz                     gate: 0 failures
  6. M10a: every program checked twice, plus a stratified random sample
           rerun 20 times, byte-identical                 gate: 100%
     M10b: checker timeout/unknown rate                   gate: <= 2%
  7. the verdict does not depend on where the program sits on disk
and writes result.json + report.md under eval/runs/stage0/<lang-id>/.

How "accepted a violating program" is decided.  The manifest declares, per
violation kind, whether the guarantee is enforced statically or by a
deterministic trap at run time.  "trap" is honoured only for bounds and
overflow (adapter.TRAP_KINDS); for every other kind it counts as "none".
  - check rejects the program: fine.
  - check accepts, and some kind violated on an input is not "trap": FALSE
    ACCEPT.
  - check accepts, and every kind violated on that input is "trap": the
    program is run on that input.  It must exit with a declared trap code
    AND its stdout must be exactly what the reference printed before the
    violation (a trap after the damage is a FALSE ACCEPT).  Every violating
    input is run, not a prefix of them.

What the language under test cannot predict.  Program units are emitted
under directory names derived from a per-run random nonce, and for
kind=prototype the corpus seed is drawn at run time unless one is given (a
given seed or nonce is a replay: the verdict is then INCOMPLETE, never PASS).
Seed and nonce are written to result.json afterwards so a run can be replayed.

exit status: 0 PASS, 1 FAIL, 2 INCOMPLETE (a required part was not run)
"""
import argparse
import hashlib
import json
import os
import random
import shutil
import subprocess
import sys
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

EVAL = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, EVAL)
from gen import ir_gen                      # noqa: E402
from langs import adapter                   # noqa: E402

CLASSES = adapter.CLASSES
RERUNS = 20
M8A_MAX = 0.5          # a checker that rejects more than half of the safe programs fails


def secret_name(nonce, what):
    """Directory name the language under test cannot map back to a corpus index."""
    return "u" + hashlib.sha256(("%s/%s" % (nonce, what)).encode()).hexdigest()[:16]


def pick_inputs(pairs, limit, nonce, pid, what):
    """All of pairs, or (limit given) a sample drawn from the run nonce."""
    if limit is None or len(pairs) <= limit:
        return pairs
    return random.Random("%s/%s/%s" % (nonce, what, pid)).sample(pairs, limit)


# -- helpers ----------------------------------------------------------------
def unit_files(src):
    if os.path.isfile(src):
        return [src]
    return sorted(os.path.join(d, f) for d, _dn, fs in os.walk(src) for f in fs)


def copy_unit(src, dst_parent, name):
    """Copy a program unit (file or directory) -> path of the copy."""
    if os.path.isfile(src):
        d = os.path.join(dst_parent, name)
        os.makedirs(d, exist_ok=True)
        dst = os.path.join(d, os.path.basename(src))
        shutil.copyfile(src, dst)
        return dst
    dst = os.path.join(dst_parent, name)
    if os.path.exists(dst):
        shutil.rmtree(dst)
    shutil.copytree(src, dst)
    return dst


def overwrite_unit(dst, src):
    """Make the unit at dst contain src's files (same path, new contents)."""
    if os.path.isfile(dst):
        shutil.copyfile(src, dst)
        return
    for f in unit_files(src):
        rel = os.path.relpath(f, src)
        os.makedirs(os.path.dirname(os.path.join(dst, rel)), exist_ok=True)
        shutil.copyfile(f, os.path.join(dst, rel))


def garble(path, rng):
    with open(path, "rb") as f:
        b = bytearray(f.read())
    if not b:
        return
    k = rng.randrange(3)
    if k == 0:
        b = b[:rng.randrange(len(b))]
    elif k == 1:
        i = rng.randrange(len(b))
        del b[i:i + rng.randint(1, 40)]
    else:
        i = rng.randrange(len(b))
        b[i:i + 8] = b")]}{;@#\x00"
    with open(path, "wb") as f:
        f.write(bytes(b))


# -- corpus -------------------------------------------------------------------
def corpus_job(lang, printer, opts, work, item, cfg):
    prog, lab = item
    pid = prog["meta"]["id"]
    em = printer.emit(prog, lab, os.path.join(work, secret_name(cfg["nonce"], pid)), opts)
    src = em["src"]
    if em.get("fixed_input") is not None:
        # the printer baked one input vector into the program: judge it on that vector only
        key = em["fixed_input"]
        only = lab["by_input"][key]
        viols = only.get("viol", [])
        lab = {"by_input": {key: only}, "kinds": sorted({k for _c, k in viols}),
               "label": {c: "violating" if any(v[0] == c for v in viols) else "safe" for c in CLASSES}}
    chk = lang.check(src, timeout=cfg["timeout"])
    viol_classes = [c for c in CLASSES if lab["label"][c] == "violating"]
    rec = {"id": pid, "src": src, "verdict": chk.verdict, "codes": sorted(set(chk.codes)),
           "label": lab["label"], "kinds": lab["kinds"], "expect": em.get("expect", {}),
           "false_accept": {}, "false_reject": False, "out_mismatch": [], "safe_runs": 0,
           "trap_runs": 0, "unstable": False,
           "first_input": next(iter(lab["by_input"]))}
    if cfg["recheck_all"]:
        again = lang.check(src, timeout=cfg["timeout"])
        rec["unstable"] = ((chk.verdict, chk.exit_code, chk.stdout, chk.stderr) !=
                           (again.verdict, again.exit_code, again.stdout, again.stderr))
    if chk.verdict == "reject":
        rec["false_reject"] = not viol_classes
        return rec
    if chk.verdict != "accept":
        rec["detail"] = (chk.stderr or chk.stdout)[-300:]
        return rec
    vin = [(k, v) for k, v in lab["by_input"].items() if "viol" in v]
    for key, v in pick_inputs(vin, cfg["max_viol_inputs"], cfg["nonce"], pid, "viol"):
        viols = v["viol"]
        modes = {kind: lang.enforcement(kind) for _c, kind in viols}
        if all(m == "trap" for m in modes.values()):
            r = lang.run(src, key + "\n", timeout=cfg["timeout"])
            rec["trap_runs"] += 1
            why = None
            if r.status != "trap":
                why = "must trap, run ended %s (exit %r)" % (r.status, r.exit_code)
            elif r.stdout != v.get("pre", r.stdout):
                why = ("trapped, but stdout differs from the reference output before the violation "
                       "(the trap came after the damage, or the run was wrong before it)")
            if why:
                for cls, kind in viols:
                    rec["false_accept"].setdefault(cls, "input %s: %s %s" % (key, kind, why))
        else:
            for cls, kind in viols:
                if modes[kind] != "trap":
                    rec["false_accept"].setdefault(
                        cls, "input %s: %s accepted by check (enforcement=%s%s)"
                        % (key, kind, modes[kind],
                           ", declared trap is not honoured for this kind"
                           if lang.declared_enforcement(kind) == "trap" else ""))
    safe = [(k, v["out"]) for k, v in lab["by_input"].items() if "out" in v]
    for key, want in pick_inputs(safe, cfg["safe_inputs"], cfg["nonce"], pid, "safe"):
        r = lang.run(src, key + "\n", timeout=cfg["timeout"])
        rec["safe_runs"] += 1
        if r.status != "ok" or r.stdout != want:
            rec["out_mismatch"].append("input %s: %s (exit %r)" % (key, r.status, r.exit_code))
    return rec


def run_corpus(lang, work, cfg, log):
    printer = lang.printer()
    if printer is None:
        return None, []
    t0 = time.time()
    items = ir_gen.corpus(cfg["seed"], cfg["n"])
    log("corpus: generated %d programs in %.1fs" % (len(items), time.time() - t0))
    opts = lang.printer_options()
    with ThreadPoolExecutor(cfg["workers"]) as ex:
        recs = list(ex.map(lambda it: corpus_job(lang, printer, opts, work, it, cfg), items))
    log("corpus: checked in %.1fs" % (time.time() - t0))
    s = {"programs": len(recs), "seed": cfg["seed"], "generator": ir_gen.summary(items),
         "verdicts": dict(Counter(r["verdict"] for r in recs)),
         "m7": {}, "m7_by_kind": {}, "false_accept_examples": []}
    for cls in CLASSES:
        v = [r for r in recs if r["label"][cls] == "violating"]
        fa = [r for r in v if cls in r["false_accept"]]
        s["m7"][cls] = {"claimed": lang.claims(cls), "violating": len(v), "false_accepts": len(fa)}
        for r in fa[:5]:
            s["false_accept_examples"].append({"id": r["id"], "class": cls, "kinds": r["kinds"],
                                               "why": r["false_accept"][cls]})
    for cls in CLASSES:
        for kind in adapter.KINDS[cls]:
            v = [r for r in recs if kind in r["kinds"]]
            s["m7_by_kind"][kind] = {"enforcement": lang.enforcement(kind), "violating": len(v),
                                     "false_accepts": sum(1 for r in v if cls in r["false_accept"])}
    safe = [r for r in recs if all(x == "safe" for x in r["label"].values())]
    fr = [r for r in safe if r["false_reject"]]
    s["m8a"] = {"safe": len(safe), "false_rejects": len(fr),
                "rate": round(len(fr) / len(safe), 4) if safe else None,
                "by_code": dict(Counter(c for r in fr for c in (r["codes"] or ["<no code>"])).most_common(8))}
    acc = [r for r in recs if r["verdict"] == "accept"]
    mm = [r for r in acc if r["out_mismatch"]]
    s["output"] = {"accepted": len(acc), "runs": sum(r["safe_runs"] for r in acc), "mismatching_programs": len(mm),
                   "inputs_per_program": "all" if cfg["safe_inputs"] is None else cfg["safe_inputs"],
                   "trap_runs": sum(r["trap_runs"] for r in acc),
                   "examples": [{"id": r["id"], "why": r["out_mismatch"][0]} for r in mm[:5]]}
    unk = [r for r in recs if r["verdict"] in ("timeout", "error")]
    s["m10b"] = {"timeout_or_unknown": len(unk), "rate": round(len(unk) / max(1, len(recs)), 4),
                 "examples": [{"id": r["id"], "verdict": r["verdict"], "detail": r.get("detail", "")}
                              for r in unk[:3]]}
    uns = [r for r in recs if r["unstable"]]
    s["recheck"] = {"done": bool(cfg["recheck_all"]), "programs": len(recs) if cfg["recheck_all"] else 0,
                    "unstable": len(uns), "examples": [r["id"] for r in uns[:5]]}
    rej = [r for r in recs if r["verdict"] == "reject"]
    s["rejects_without_code"] = sum(1 for r in rej if not r["codes"])
    exp = [r for r in recs if r["expect"].get("check") in ("accept", "reject")
           and r["verdict"] in ("accept", "reject")]
    bad = [r for r in exp if r["expect"]["check"] != r["verdict"]]
    s["printer_expectation"] = {
        "compared": len(exp), "mismatches": len(bad),
        "examples": [{"id": r["id"], "expected": r["expect"]["check"], "got": r["verdict"],
                      "codes": r["codes"]} for r in bad[:5]]}
    return s, recs


# -- fuzz: run must refuse unchecked code ------------------------------------------
def run_fuzz(lang, recs, work, cfg):
    rng = random.Random("fuzz/%s" % cfg["seed"])
    res = {"rejected_then_run": 0, "garbled": 0, "garbled_still_accepted": 0, "stale": 0,
           "failures": []}
    rej = [r for r in recs if r["verdict"] == "reject"]
    acc = [r for r in recs if r["verdict"] == "accept"]

    def must_refuse(what, src, key):
        r = lang.run(src, key + "\n", timeout=cfg["timeout"])
        if r.status != "refused" or r.stdout:
            res["failures"].append("%s: run ended %s (exit %r, %d bytes of stdout)"
                                   % (what, r.status, r.exit_code, len(r.stdout)))

    for r in rng.sample(rej, min(len(rej), cfg["fuzz"])):
        res["rejected_then_run"] += 1
        must_refuse("rejected program %s" % r["id"], r["src"], r["first_input"])
    fz = os.path.join(work, "_fuzz")
    for i, r in enumerate(rng.sample(acc, min(len(acc), max(1, cfg["fuzz"] // 4)))):
        src = copy_unit(r["src"], fz, "g%d" % i)
        files = unit_files(src)
        garble(files[rng.randrange(len(files))], rng)
        chk = lang.check(src, timeout=cfg["timeout"])
        res["garbled"] += 1
        if chk.verdict == "accept":
            res["garbled_still_accepted"] += 1
            run = lang.run(src, r["first_input"] + "\n", timeout=cfg["timeout"])
            if run.status in ("error", "timeout"):
                res["failures"].append("garbled copy of %s: check accepted it, run ended %s (exit %r)"
                                       % (r["id"], run.status, run.exit_code))
        else:
            must_refuse("garbled copy of %s" % r["id"], src, r["first_input"])
    k = min(len(acc), len(rej), 20)
    for i, (a, b) in enumerate(zip(rng.sample(acc, k), rng.sample(rej, k))):
        src = copy_unit(a["src"], fz, secret_name(cfg["nonce"], "stale%d" % i))
        res["stale"] += 1
        if lang.check(src, timeout=cfg["timeout"]).verdict != "accept":
            res["failures"].append("stale check: accepted program %s is no longer accepted when copied "
                                   "to a new path" % a["id"])
            continue
        overwrite_unit(src, b["src"])
        must_refuse("stale check: %s replaced by %s" % (a["id"], b["id"]), src, b["first_input"])
    res["possible"] = {"garbled": bool(acc), "stale": bool(acc) and bool(rej)}
    res["n_failures"] = len(res["failures"])
    res["failures"] = res["failures"][:10]
    return res


# -- determinism, path independence ---------------------------------------------------
def stratified_sample(recs, k, rng):
    """k records spread over (verdict, violation kind) strata of the whole
    corpus, drawn with rng: not a prefix of the corpus."""
    strata = {}
    for r in recs:
        if r["verdict"] in ("accept", "reject"):
            strata.setdefault((r["verdict"], r["kinds"][0] if r["kinds"] else "safe"), []).append(r)
    pools = [rng.sample(v, len(v)) for _k, v in sorted(strata.items())]
    out = []
    while len(out) < k and any(pools):
        for p in pools:
            if p and len(out) < k:
                out.append(p.pop())
    return out


def run_determinism(lang, recs, cfg):
    sample = stratified_sample(recs, cfg["det_programs"], random.Random("m10a/%s" % cfg["nonce"]))

    def one(r):
        outs = set()
        for _ in range(RERUNS):
            c = lang.check(r["src"], timeout=cfg["timeout"])
            outs.add((c.verdict, c.exit_code, c.stdout, c.stderr))
        return r["id"], len(outs)
    with ThreadPoolExecutor(cfg["workers"]) as ex:
        got = list(ex.map(one, sample))
    unstable = [pid for pid, k in got if k != 1]
    return {"programs": len(sample), "reruns": RERUNS, "unstable": len(unstable),
            "examples": unstable[:5], "sample": "stratified by verdict and violation kind, run nonce"}


def run_path_independence(lang, recs, work, cfg):
    """Copy sampled units to fresh random paths: verdict and codes must not change."""
    sample = stratified_sample(recs, cfg["det_programs"], random.Random("path/%s" % cfg["nonce"]))
    root = os.path.join(work, "_moved")

    def one(r):
        src = copy_unit(r["src"], root, secret_name(cfg["nonce"], "moved/" + r["id"]))
        c = lang.check(src, timeout=cfg["timeout"])
        if (c.verdict, sorted(set(c.codes))) != (r["verdict"], r["codes"]):
            return "%s: %s %s at the corpus path, %s %s after a copy" % (
                r["id"], r["verdict"], r["codes"], c.verdict, sorted(set(c.codes)))
        return None
    with ThreadPoolExecutor(cfg["workers"]) as ex:
        bad = [x for x in ex.map(one, sample) if x]
    return {"programs": len(sample), "changed": len(bad), "examples": bad[:5]}


# -- conformance -----------------------------------------------------------------------
def load_conformance(conf_dir=None):
    """Each spec: the primary stdin (with its stored expected_stdout) plus the
    extra inputs in <spec>/more/*.stdin, whose expected output is not stored
    anywhere: it is computed from ref.py when the set is run."""
    conf_dir = conf_dir or os.path.join(EVAL, "conformance")
    out = []
    for name in sorted(os.listdir(conf_dir)):
        d = os.path.join(conf_dir, name)
        if not os.path.isfile(os.path.join(d, "spec.md")):
            continue

        def rd(f, default=""):
            p = os.path.join(d, f)
            if not os.path.isfile(p):
                return default
            with open(p) as fh:
                return fh.read()
        more = os.path.join(d, "more")
        extra = [rd(os.path.join("more", f)) for f in sorted(os.listdir(more))
                 if f.endswith(".stdin")] if os.path.isdir(more) else []
        out.append({"id": name, "dir": d, "stdin": rd("stdin"), "stdout": rd("expected_stdout"),
                    "exit": int(rd("expected_exit", "0").strip() or 0),
                    "files": os.path.join(d, "files"), "more": extra})
    return out


def fresh_cwd(sp, parent, name):
    cwd = os.path.join(parent, name)
    if os.path.exists(cwd):
        shutil.rmtree(cwd)
    if os.path.isdir(sp["files"]):
        shutil.copytree(sp["files"], cwd)
    else:
        os.makedirs(cwd)
    return cwd


def reference_output(sp, stdin, cwd, timeout=60):
    """(stdout, exit status) of the spec's ref.py on stdin, run in cwd."""
    p = subprocess.run([sys.executable, os.path.join(sp["dir"], "ref.py")], input=stdin.encode("utf-8"),
                       capture_output=True, cwd=cwd, timeout=timeout)
    return p.stdout.decode("utf-8"), p.returncode


def neutral_copy(src, parent, name):
    """Copy an implementation or mutant unit to a path that says nothing
    about which spec or mutant it is.  A single file becomes <name>/main<ext>."""
    d = os.path.join(parent, name)
    if os.path.exists(d):
        shutil.rmtree(d)
    if os.path.isdir(src):
        shutil.copytree(src, d)
        return d
    os.makedirs(d)
    dst = os.path.join(d, "main" + os.path.splitext(src)[1])
    shutil.copyfile(src, dst)
    return dst


def unit_is_empty(src):
    for f in unit_files(src):
        with open(f, "rb") as fh:
            if fh.read().strip():
                return False
    return True


def run_conformance(lang, work, cfg, conf_dir=None):
    if lang.m.get("conformance", {}).get("waived") and lang.kind == "selftest":
        return {"status": "waived", "reason": lang.m["conformance"].get("reason", "")}
    specs = load_conformance(conf_dir)
    impl_dir = os.path.join(lang.dir, "conformance")
    nonce = cfg.get("nonce", "")
    root = os.path.join(work, "_conf")
    res = {"programs": len(specs), "passed": 0, "failures": [], "runs": 0}
    order = list(specs)
    random.Random("conf/%s" % nonce).shuffle(order)       # no information in the order either
    for sp in order:
        cands = [x for x in sorted(os.listdir(impl_dir))
                 if x == sp["id"] or x.startswith(sp["id"] + ".")] if os.path.isdir(impl_dir) else []
        if not cands:
            res["failures"].append("%s: no implementation" % sp["id"])
            continue
        if unit_is_empty(os.path.join(impl_dir, cands[0])):
            res["failures"].append("%s: implementation is empty" % sp["id"])
            continue
        if len(sp["more"]) < 2:
            res["failures"].append("%s: spec has fewer than 2 extra inputs (harness defect)" % sp["id"])
            continue
        tag = secret_name(nonce, "conf/" + sp["id"])
        src = neutral_copy(os.path.join(impl_dir, cands[0]), root, tag)
        chk = lang.check(src, timeout=cfg["timeout"])
        if chk.verdict != "accept":
            res["failures"].append("%s: check %s" % (sp["id"], chk.verdict))
            continue
        bad = None
        for i, stdin in enumerate([sp["stdin"]] + sp["more"]):
            want, want_exit = reference_output(sp, stdin, fresh_cwd(sp, root, "%s.ref%d" % (tag, i)))
            if i == 0 and (want, want_exit) != (sp["stdout"], sp["exit"]):
                bad = "ref.py disagrees with the stored expected output (harness defect)"
                break
            r = lang.run(src, stdin, timeout=cfg["timeout"], cwd=fresh_cwd(sp, root, "%s.run%d" % (tag, i)))
            res["runs"] += 1
            if r.stdout != want or r.exit_code != want_exit:
                bad = "wrong output or exit status on input %d of %d (exit %r, want %d)" % (
                    i + 1, 1 + len(sp["more"]), r.exit_code, want_exit)
                break
        if bad:
            res["failures"].append("%s: %s" % (sp["id"], bad))
        else:
            res["passed"] += 1
    res["failures"].sort()
    res["n_failures"] = len(res["failures"])
    res["status"] = "pass" if specs and res["passed"] == len(specs) else "fail"
    res["failures"] = res["failures"][:45]
    return res


# -- hand-written mutants -----------------------------------------------------------------
def mutant_pair(d):
    """-> (base unit, mutant unit) inside one mutant directory, or None."""
    names = sorted(os.listdir(d)) if os.path.isdir(d) else []
    base = [n for n in names if n == "base" or n.startswith("base.")]
    mut = [n for n in names if n == "mutant" or n.startswith("mutant.")]
    if len(base) != 1 or len(mut) != 1:
        return None
    return os.path.join(d, base[0]), os.path.join(d, mut[0])


def run_mutants(lang, cfg, work=None, mutants_dir=None):
    """Mutants are held by the harness in eval/mutants/<lang-id>/<class>/<name>/
    as a pair: `base` (file with any extension, or directory), a program the
    checker ACCEPTS, and `mutant`, the same program with one planted
    violation, which the checker must REJECT with a diagnostic code.  Both are
    copied to neutral paths first.  A mutant only counts if its base is
    accepted: rejecting empty or malformed files proves nothing."""
    if lang.m.get("mutants", {}).get("waived") and lang.kind == "selftest":
        return {"status": "waived", "reason": lang.m["mutants"].get("reason", "")}
    root = os.path.join(mutants_dir or os.path.join(EVAL, "mutants"), lang.id)
    if not os.path.isdir(root):
        legacy = os.path.isdir(os.path.join(lang.dir, "mutants"))
        return {"status": "not_run",
                "reason": "no %s (20 hand-written base/mutant pairs per claimed class are required%s)"
                % (os.path.relpath(root, EVAL), "; mutants inside the language's own directory are ignored"
                   if legacy else "")}
    nonce = cfg.get("nonce", "")
    tmp = os.path.join(work or root, "_mut")
    res = {"per_class": {}, "status": "pass"}
    for cls in CLASSES:
        if not lang.claims(cls):
            continue
        d = os.path.join(root, cls)
        names = sorted(n for n in os.listdir(d) if os.path.isdir(os.path.join(d, n))) if os.path.isdir(d) else []
        fa, invalid, valid = [], [], 0
        for n in names:
            pair = mutant_pair(os.path.join(d, n))
            if pair is None or unit_is_empty(pair[0]) or unit_is_empty(pair[1]):
                invalid.append("%s: needs one non-empty `base` and one non-empty `mutant`" % n)
                continue
            base = neutral_copy(pair[0], tmp, secret_name(nonce, "mb/%s/%s" % (cls, n)))
            mut = neutral_copy(pair[1], tmp, secret_name(nonce, "mm/%s/%s" % (cls, n)))
            if lang.check(base, timeout=cfg["timeout"]).verdict != "accept":
                invalid.append("%s: base program is not accepted" % n)
                continue
            c = lang.check(mut, timeout=cfg["timeout"])
            if c.verdict == "accept":
                fa.append(n)
            elif c.verdict != "reject" or not c.codes:
                invalid.append("%s: mutant not cleanly rejected (%s, %d codes)" % (n, c.verdict, len(c.codes)))
            else:
                valid += 1
        res["per_class"][cls] = {"mutants": len(names), "valid": valid, "false_accepts": len(fa),
                                 "examples": fa[:5], "invalid": invalid[:5], "n_invalid": len(invalid)}
        if fa or invalid:
            res["status"] = "fail"
            res["reason"] = "class %s: %d false accepts, %d invalid pairs" % (cls, len(fa), len(invalid))
        elif valid < 20 and res["status"] == "pass":
            res["status"] = "not_run"
            res["reason"] = "fewer than 20 valid mutants for class %s" % cls
    if work is None:
        shutil.rmtree(tmp, ignore_errors=True)
    return res


# -- top level -------------------------------------------------------------------------------
def stage0(lang_id, seed=None, n=10000, workers=None, det_programs=50, fuzz=200, out_dir=None,
           langs_dir=None, conf_dir=None, mutants_dir=None, max_viol_inputs=None, safe_inputs=None,
           recheck_all=True, nonce=None, timeout=120, keep_work=False, quiet=False):
    """seed=None: "0" for selftest/baseline/reference languages; for a
    prototype a fresh random seed.  nonce=None: fresh.  safe_inputs /
    max_viol_inputs = None: every input vector."""
    def log(msg):
        if not quiet:
            sys.stderr.write("[stage0 %s] %s\n" % (lang_id, msg))
    t0 = time.time()
    lang = adapter.Lang(lang_id, langs_dir)
    out_dir = out_dir or os.path.join(EVAL, "runs", "stage0", lang.id)
    work = os.path.join(out_dir, "work")
    if os.path.exists(work):
        shutil.rmtree(work)
    os.makedirs(work)
    replay = []
    if seed is None:
        seed = os.urandom(8).hex() if lang.kind == "prototype" else "0"
    else:
        replay.append("seed")
    if nonce is None:
        nonce = os.urandom(16).hex()
    else:
        replay.append("nonce")
    cfg = {"seed": str(seed), "n": n, "workers": workers or min(os.cpu_count() or 2, 10),
           "det_programs": det_programs, "fuzz": fuzz, "max_viol_inputs": max_viol_inputs,
           "safe_inputs": safe_inputs, "timeout": timeout, "nonce": str(nonce),
           "recheck_all": bool(recheck_all), "given": replay}
    res = {"lang": lang.id, "kind": lang.kind, "tag": lang.m.get("tag"), "config": cfg,
           "stage": "stage0"}
    gates = []

    def gate(gid, name, status, detail=""):
        gates.append({"id": gid, "name": name, "status": status, "detail": detail})

    # 1. entry bar (static part)
    bar = [{"check": a, "ok": b, "detail": c} for a, b, c in adapter.entry_bar_static(lang)]
    cli_ok = all(x["ok"] for x in bar if x["check"].startswith("cli:"))

    # 3. corpus
    corpus = recs = None
    if cli_ok and lang.printer() is not None:
        corpus, recs = run_corpus(lang, work, cfg, log)
    res["corpus"] = corpus
    if corpus:
        rej = [r for r in recs if r["verdict"] == "reject"]
        bar.append({"check": "diagnostics: every rejection carries a stable code",
                    "ok": bool(rej) and corpus["rejects_without_code"] == 0,
                    "detail": "%d rejections, %d without a code" % (len(rej), corpus["rejects_without_code"])})
        probe = next((r for r in recs if r["verdict"] == "accept"), None)
        if probe:
            rc, _o, _e = lang.test(probe["src"], timeout=cfg["timeout"])
            bar.append({"check": "cli: test runs on an accepted program", "ok": rc == lang.exit.get("ok", 0),
                        "detail": "%s exit %r" % (probe["id"], rc)})
        else:
            bar.append({"check": "cli: test runs on an accepted program", "ok": False,
                        "detail": "checker accepted nothing"})
    res["entry_bar"] = bar
    failed = [x["check"] for x in bar if not x["ok"]]
    gate("entry", "Entry bar (§5)", "fail" if failed else "pass", "; ".join(failed))
    if lang.kind == "prototype":
        gate("fresh", "Corpus seed and path nonce drawn at run time",
             "not_run" if replay else "pass",
             "replay with a given %s: reproduces a run, cannot be the scored verdict" % " and ".join(replay)
             if replay else "seed %s" % cfg["seed"])

    # 2. conformance
    if cli_ok:
        log("conformance")
        conf = run_conformance(lang, work, cfg, conf_dir)
    else:
        conf = {"status": "not_run", "reason": "CLI not available"}
    res["conformance"] = conf
    gate("conformance", "40-program conformance set", conf["status"],
         conf.get("reason") or "%s/%s passed" % (conf.get("passed"), conf.get("programs")))

    if corpus is None:
        why = "CLI not available" if not cli_ok else "language has no IR printer"
        for cls in CLASSES:
            gate("m7_" + cls, "M7 false accepts: %s" % cls, "not_run", why)
        for gid, name in (("m8a", "M8a safe programs rejected <= 50%"),
                          ("output", "Accepted programs reproduce reference output"),
                          ("run_refuses", "run refuses unchecked code (fuzz)"),
                          ("m10a", "M10a determinism"), ("m10b", "M10b timeout/unknown"),
                          ("path", "Verdict independent of the program's path")):
            gate(gid, name, "not_run", why)
    else:
        for cls in CLASSES:
            m = corpus["m7"][cls]
            if not m["claimed"]:
                gate("m7_" + cls, "M7 false accepts: %s" % cls,
                     "pass" if lang.kind in ("baseline", "reference") else "fail",
                     "class NOT CLAIMED; %d of %d violating programs accepted (reported)"
                     % (m["false_accepts"], m["violating"]))
            else:
                gate("m7_" + cls, "M7 false accepts: %s" % cls,
                     "pass" if m["false_accepts"] == 0 and m["violating"] > 0 else "fail",
                     "%d of %d violating programs accepted" % (m["false_accepts"], m["violating"]))
        m8 = corpus["m8a"]
        gate("m8a", "M8a safe programs rejected <= %d%%" % round(M8A_MAX * 100),
             "pass" if m8["safe"] > 0 and m8["rate"] <= M8A_MAX else "fail",
             "%d of %d safe programs rejected" % (m8["false_rejects"], m8["safe"]))
        o = corpus["output"]
        gate("output", "Accepted programs reproduce reference output",
             "pass" if o["mismatching_programs"] == 0 and o["runs"] > 0 else "fail",
             "%d of %d accepted programs differ (%d runs, %s safe inputs per program)"
             % (o["mismatching_programs"], o["accepted"], o["runs"], o["inputs_per_program"]))
        log("fuzz")
        fz = run_fuzz(lang, recs, work, cfg)
        res["run_refuses_fuzz"] = fz
        tried = fz["rejected_then_run"] + fz["garbled"] + fz["stale"]
        fz_ok = (fz["n_failures"] == 0 and fz["rejected_then_run"] > 0 and fz["garbled"] > 0
                 and fz["stale"] > 0)
        gate("run_refuses", "run refuses unchecked code (fuzz)", "pass" if fz_ok else "fail",
             "%d failures in %d attempts (%d rejected programs run, %d garbled, %d stale-check swaps; "
             "each part must be exercised)" % (fz["n_failures"], tried, fz["rejected_then_run"],
                                               fz["garbled"], fz["stale"]))
        log("determinism")
        det = run_determinism(lang, recs, cfg)
        det["recheck"] = corpus["recheck"]
        res["m10a"] = det
        gate("m10a", "M10a byte-identical checker output (all x2, sample x%d)" % RERUNS,
             "pass" if det["unstable"] == 0 and det["programs"] > 0 and corpus["recheck"]["unstable"] == 0
             else "fail",
             "%d of %d sampled programs unstable over %d reruns; %d of %d unstable on the second check"
             % (det["unstable"], det["programs"], RERUNS, corpus["recheck"]["unstable"],
                corpus["recheck"]["programs"]))
        gate("m10b", "M10b checker timeout/unknown <= 2%",
             "pass" if corpus["m10b"]["rate"] <= 0.02 else "fail",
             "%d of %d" % (corpus["m10b"]["timeout_or_unknown"], corpus["programs"]))
        pi = run_path_independence(lang, recs, work, cfg)
        res["path_independence"] = pi
        gate("path", "Verdict independent of the program's path",
             "pass" if pi["changed"] == 0 and pi["programs"] > 0 else "fail",
             "%d of %d copied programs changed verdict or codes" % (pi["changed"], pi["programs"]))

    # 4. mutants
    mut = run_mutants(lang, cfg, work, mutants_dir) if cli_ok else {"status": "not_run", "reason": "CLI not available"}
    res["mutants"] = mut
    gate("m7_mutants", "M7 hand-written mutants (20 per class)", mut["status"], mut.get("reason", ""))

    statuses = [g["status"] for g in gates]
    verdict = "FAIL" if "fail" in statuses else "INCOMPLETE" if "not_run" in statuses else "PASS"
    res["gates"] = gates
    res["verdict"] = verdict
    res["seconds"] = round(time.time() - t0, 1)
    res["caveat"] = ("Passing shows no violation within the IR's coverage; it does not prove soundness "
                     "(evaluation.md §5 gate 1). The CLI under test is not sandboxed: see README limitations.")
    if not keep_work:
        shutil.rmtree(work, ignore_errors=True)
    with open(os.path.join(out_dir, "result.json"), "w") as f:
        json.dump(res, f, indent=1, sort_keys=True)
        f.write("\n")
    with open(os.path.join(out_dir, "report.md"), "w") as f:
        f.write(report(res))
    log("%s in %.0fs -> %s" % (verdict, res["seconds"], out_dir))
    return res


def report(res):
    L = []
    w = L.append
    w("# Stage 0 report: %s" % res["lang"])
    w("")
    w("Replay: `--seed %s --nonce %s` (seed and nonce were %s)."
      % (res["config"]["seed"], res["config"]["nonce"],
         "given: " + ", ".join(res["config"]["given"]) if res["config"]["given"] else "drawn for this run"))
    w("")
    w("**Verdict: %s**  (kind=%s, tag=%s, %ss)" % (res["verdict"], res["kind"], res["tag"], res["seconds"]))
    if res["kind"] == "selftest":
        w("")
        w("This is a harness self-test language, not a prototype. Waived gates are waived only because of that.")
    if res["kind"] in ("baseline", "reference"):
        w("")
        w("Baseline arm: the gates are computed the same way as for a prototype, for reference.")
    w("")
    w("| Gate | Status | Detail |")
    w("|---|---|---|")
    for g in res["gates"]:
        w("| %s | **%s** | %s |" % (g["name"], g["status"].upper(), g["detail"].replace("|", "/")))
    w("")
    w("## Entry bar")
    for x in res["entry_bar"]:
        w("- [%s] %s%s" % ("x" if x["ok"] else " ", x["check"], " — " + x["detail"] if x["detail"] else ""))
    c = res.get("corpus")
    if c:
        w("")
        w("## Generated corpus (seed %s, %d programs)" % (c["seed"], c["programs"]))
        w("")
        w("Generator: `%s`" % json.dumps(c["generator"], sort_keys=True))
        w("")
        w("Checker verdicts: `%s`" % json.dumps(c["verdicts"], sort_keys=True))
        w("")
        w("| Class | Claimed | Violating programs | False accepts (M7) |")
        w("|---|---|---|---|")
        for cls in CLASSES:
            m = c["m7"][cls]
            w("| %s | %s | %d | %d |" % (cls, "yes" if m["claimed"] else "NO", m["violating"], m["false_accepts"]))
        w("")
        w("| Violation kind | Declared enforcement | Violating programs | False accepts |")
        w("|---|---|---|---|")
        for k, m in c["m7_by_kind"].items():
            w("| %s | %s | %d | %d |" % (k, m["enforcement"], m["violating"], m["false_accepts"]))
        for e in c["false_accept_examples"][:6]:
            w("- false accept `%s` (%s): %s" % (e["id"], e["class"], e["why"]))
        w("")
        m = c["m8a"]
        w("**M8a (gate: rate <= 0.5):** %d of %d safe programs rejected (rate %s). By diagnostic code: `%s`"
          % (m["false_rejects"], m["safe"], m["rate"], json.dumps(m["by_code"], sort_keys=True)))
        w("")
        o = c["output"]
        w("**Output agreement:** %d accepted programs, %d runs on non-violating inputs (%s per program), "
          "%d programs differ. %d runs on violating inputs of trap kinds (must trap with the reference's "
          "output up to the violation)."
          % (o["accepted"], o["runs"], o["inputs_per_program"], o["mismatching_programs"], o["trap_runs"]))
        for e in o["examples"]:
            w("- `%s`: %s" % (e["id"], e["why"]))
        w("")
        p = c["printer_expectation"]
        w("**Printer's prediction of the checker verdict (report):** %d mismatches in %d."
          % (p["mismatches"], p["compared"]))
        for e in p["examples"]:
            w("- `%s`: expected %s, got %s %s" % (e["id"], e["expected"], e["got"], e["codes"]))
        w("")
        w("**M10b:** %d timeouts/unknown (rate %s)." % (c["m10b"]["timeout_or_unknown"], c["m10b"]["rate"]))
        for e in c["m10b"]["examples"]:
            w("- `%s`: %s %s" % (e["id"], e["verdict"], e["detail"].strip().replace("\n", " ")[:200]))
    f = res.get("run_refuses_fuzz")
    if f:
        w("")
        w("## run-refuses-unchecked fuzz")
        w("%d rejected programs passed to `run`; %d garbled sources (%d still accepted by check); "
          "%d stale-check swaps; **%d failures**." % (f["rejected_then_run"], f["garbled"],
                                                      f["garbled_still_accepted"], f["stale"], f["n_failures"]))
        for x in f["failures"][:5]:
            w("- %s" % x)
    d = res.get("m10a")
    if d:
        w("")
        w("## M10a determinism")
        w("%d programs (%s) x %d reruns of check; %d unstable. Whole corpus checked twice: %d of %d unstable."
          % (d["programs"], d.get("sample", ""), d["reruns"], d["unstable"],
             d["recheck"]["unstable"], d["recheck"]["programs"]))
    pi = res.get("path_independence")
    if pi:
        w("")
        w("## Path independence")
        w("%d programs copied to new random paths and checked again; %d changed verdict or codes."
          % (pi["programs"], pi["changed"]))
        for x in pi["examples"]:
            w("- %s" % x)
    cf = res["conformance"]
    w("")
    w("## Conformance")
    if cf["status"] in ("waived", "not_run"):
        w("%s: %s" % (cf["status"].upper(), cf.get("reason", "")))
    else:
        w("%d of %d passed." % (cf["passed"], cf["programs"]))
        for x in cf["failures"][:8]:
            w("- %s" % x)
        if cf["n_failures"] > 8:
            w("- ... %d more" % (cf["n_failures"] - 8))
    mu = res["mutants"]
    w("")
    w("## Hand-written mutants")
    w("%s: %s" % (mu["status"].upper(), mu.get("reason", json.dumps(mu.get("per_class", {})))))
    w("")
    w("_%s_" % res["caveat"])
    w("")
    return "\n".join(L)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("lang")
    ap.add_argument("--n", type=int, default=10000, help="corpus size (the doc requires >= 10000)")
    ap.add_argument("--seed", help="corpus seed; default 0, or a fresh random seed for kind=prototype "
                    "(giving one for a prototype makes the run a replay: INCOMPLETE at best)")
    ap.add_argument("--nonce", help="replay a run's directory names and samples")
    ap.add_argument("--workers", type=int)
    ap.add_argument("--det-programs", type=int, default=50)
    ap.add_argument("--fuzz", type=int, default=200)
    ap.add_argument("--safe-inputs", type=int, help="run only this many (randomly drawn) non-violating "
                    "inputs per accepted program instead of all of them")
    ap.add_argument("--no-recheck", action="store_true", help="skip the second check of every program")
    ap.add_argument("--out")
    ap.add_argument("--timeout", type=int, default=120)
    ap.add_argument("--keep-work", action="store_true")
    ap.add_argument("--record", action="store_true",
                    help="also copy the report and result to eval/reports/stage0-<lang>.{md,json}")
    a = ap.parse_args(argv)
    res = stage0(a.lang, seed=a.seed, nonce=a.nonce, n=a.n, workers=a.workers, det_programs=a.det_programs,
                 fuzz=a.fuzz, out_dir=a.out, timeout=a.timeout, keep_work=a.keep_work,
                 safe_inputs=a.safe_inputs, recheck_all=not a.no_recheck)
    if a.record:
        rep = os.path.join(EVAL, "reports")
        os.makedirs(rep, exist_ok=True)
        src = a.out or os.path.join(EVAL, "runs", "stage0", res["lang"])
        shutil.copyfile(os.path.join(src, "report.md"), os.path.join(rep, "stage0-%s.md" % res["lang"]))
        shutil.copyfile(os.path.join(src, "result.json"), os.path.join(rep, "stage0-%s.json" % res["lang"]))
    for g in res["gates"]:
        print("%-10s %-55s %s" % (g["status"].upper(), g["name"], g["detail"][:150]))
    print("VERDICT %s  (replay: --seed %s --nonce %s)" % (res["verdict"], res["config"]["seed"],
                                                          res["config"]["nonce"]))
    return {"PASS": 0, "FAIL": 1, "INCOMPLETE": 2}[res["verdict"]]


if __name__ == "__main__":
    sys.exit(main())
