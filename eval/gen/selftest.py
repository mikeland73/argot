"""Cross-check the reference interpreter's labels against independent methods.

  1. ir_alt (value semantics, syntactic alias check, static capability tags)
     on every input vector: brute-force input enumeration.
       - no-violation inputs: outputs must be identical
       - memory / authority violations: the same class and kind must be found
  2. Exhaustive schedule enumeration (ir_alt.par) for races:
       - an input the monitor calls race-free must never diverge across
         schedules (hard disagreement if it does)
       - an input the monitor calls racy is "confirmed" if some schedule
         diverges; unconfirmed races are counted, not failed, because a race
         need not change the result
  3. The generator's intent (which violation it meant to plant).

Usage: python3 -m gen.selftest [seed] [n] [schedule-limit]
"""
import json
import sys
from collections import Counter

from . import ir_alt, ir_gen
from .ir import input_vectors, input_key


def check_program(item, limit=500):
    prog, lab = item
    c = Counter()
    bad = []
    pid = prog["meta"]["id"]
    for vec in input_vectors(prog):
        key = input_key(vec)
        ref = lab["by_input"][key]
        alt = ir_alt.run(prog, vec, limit=limit)
        c["inputs"] += 1
        for exhaustive, count in alt["pars"]:
            c["pars_exhaustive" if exhaustive else "pars_sampled"] += 1
            c["schedules"] += count
        ref_v = ref.get("viol", [])
        alt_v = alt["viol"]
        ref_race = any(v[0] == "race" for v in ref_v)
        alt_race = any(v[0] == "race" for v in alt_v)
        if ref_race:
            c["race_inputs"] += 1
            c["race_confirmed_by_divergence" if alt_race else "race_no_divergence"] += 1
            continue
        if alt_race:
            c["DISAGREE_race_missed_by_monitor"] += 1
            bad.append((pid, key, "schedules diverge but monitor saw no race"))
            continue
        if not ref_v and not alt_v:
            if ref["out"] != alt["out"]:
                c["DISAGREE_output"] += 1
                bad.append((pid, key, "outputs differ"))
            else:
                c["agree_output"] += 1
            continue
        if [v[:2] for v in ref_v] != [v[:2] for v in alt_v]:
            c["DISAGREE_violation"] += 1
            bad.append((pid, key, "ref %r alt %r" % (ref_v, alt_v)))
        elif ref.get("pre", alt["out"]) != alt["out"]:
            c["DISAGREE_output_before_violation"] += 1
            bad.append((pid, key, "output before the violation differs"))
        else:
            c["agree_violation"] += 1
    if not prog["meta"]["intent_met"]:
        c["intent_not_met"] += 1
    return c, bad


def _job(args):
    seed, i, limit = args
    return check_program(ir_gen.generate(seed, i), limit)


def selftest(seed="0", n=300, limit=500, workers=None):
    import multiprocessing
    import os
    jobs = [(seed, i, limit) for i in range(n)]
    workers = workers or min(os.cpu_count() or 1, 8)
    if n < 32 or workers == 1:
        results = [_job(j) for j in jobs]
    else:
        with multiprocessing.Pool(workers) as pool:
            results = pool.map(_job, jobs, chunksize=8)
    total = Counter()
    bad = []
    for c, b in results:
        total.update(c)
        bad.extend(b)
    total["programs"] = n
    disagreements = sum(v for k, v in total.items() if k.startswith("DISAGREE"))
    return {"seed": seed, "counts": dict(sorted(total.items())),
            "disagreements": disagreements, "examples": bad[:20]}


if __name__ == "__main__":
    a = sys.argv[1:]
    r = selftest(a[0] if a else "0", int(a[1]) if len(a) > 1 else 300,
                 int(a[2]) if len(a) > 2 else 500)
    print(json.dumps(r, indent=1))
    sys.exit(1 if r["disagreements"] else 0)
